//! HDD-friendly loading: files are sorted by on-disk location and read by a few sequential lanes
//! (ideally one per disk or mirror) with bounded read-ahead, while consumers decode in parallel.
//! Physical ordering and read-ahead are Linux-only; other Unix systems order by inode, others by path.

mod lane;
mod location;
#[cfg(test)]
mod tests;

use std::{
    io,
    num::NonZeroUsize,
    ops::Deref,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
};

use crossbeam_channel::{Receiver, bounded};
use log::{debug, error};

use self::lane::{ByteBudget, Cancellation, Reservation, read_lane};

/// Bytes each lane hints ahead of the file it is reading.
pub const DEFAULT_LANE_READAHEAD_BYTES: u64 = 32 * 1024 * 1024;
/// Upper bound for file contents that have been read but not yet consumed.
pub const DEFAULT_MAX_BUFFERED_BYTES: u64 = 512 * 1024 * 1024;
pub const MAX_LANES: usize = 64;

/// An item that can be loaded by [`DiskOrderLoader`].
pub trait DiskOrderItem: Send + 'static {
    fn disk_order_path(&self) -> &Path;
    /// Expected size, used for read-ahead planning only; reads are sized from the open file.
    fn disk_order_size(&self) -> u64;
}

#[derive(Debug, Clone, Copy)]
pub struct DiskOrderConfig {
    /// Sequential reader threads; capped at [`MAX_LANES`] and the number of items.
    pub lanes: NonZeroUsize,
    pub lane_readahead_bytes: u64,
    pub max_buffered_bytes: u64,
    /// Larger files are not read by the lanes and come back as [`FileContents::Skipped`].
    pub max_file_size: u64,
}

impl DiskOrderConfig {
    pub fn new(lanes: NonZeroUsize, max_file_size: u64) -> Self {
        Self {
            lanes,
            lane_readahead_bytes: DEFAULT_LANE_READAHEAD_BYTES,
            max_buffered_bytes: DEFAULT_MAX_BUFFERED_BYTES,
            max_file_size,
        }
    }
}

pub enum FileContents {
    Loaded(BufferedBytes),
    /// Not read by the lane (above `max_file_size`); the consumer should use its own path-based loading.
    Skipped,
    /// Raw I/O error, or a panic while reading; the path is available from the item.
    Failed(io::Error),
}

pub struct LoadedItem<T> {
    pub item: T,
    pub contents: FileContents,
}

/// File contents whose memory is returned to the loader's budget when dropped.
pub struct BufferedBytes {
    data: Vec<u8>,
    _reservation: Reservation,
}

impl Deref for BufferedBytes {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        &self.data
    }
}

/// Error from [`DiskOrderLoader::start`]; the items are handed back so the caller can fall back.
pub struct StartError<T> {
    pub items: Vec<T>,
    pub error: io::Error,
}

/// Owns the lane threads. Dropping it cancels outstanding reads and joins all lanes.
pub struct DiskOrderLoader<T> {
    receiver: Option<Receiver<LoadedItem<T>>>,
    workers: Vec<JoinHandle<()>>,
    cancellation: Cancellation,
    budget: Arc<ByteBudget>,
}

impl<T: DiskOrderItem> DiskOrderLoader<T> {
    /// Sorts `items` by disk location and starts the lanes. When `stop_flag` is set during sorting,
    /// the loader yields nothing.
    pub fn start(items: Vec<T>, config: DiskOrderConfig, stop_flag: &Arc<AtomicBool>) -> Result<Self, StartError<T>> {
        let cancellation = Cancellation {
            stop_flag: Arc::clone(stop_flag),
            cancelled: Arc::new(AtomicBool::new(false)),
        };
        let budget = Arc::new(ByteBudget::new(config.max_buffered_bytes));
        let lane_count = config.lanes.get().min(MAX_LANES).min(items.len());
        if lane_count == 0 {
            return Ok(Self::finished(cancellation, budget));
        }
        let Some(sorted) = location::sort_by_disk_location(items, stop_flag) else {
            return Ok(Self::finished(cancellation, budget));
        };
        debug!("DiskOrderLoader - {} files in {lane_count} lane(s)", sorted.len());

        let lanes = split_into_lanes(sorted, lane_count);
        let (sender, receiver) = bounded(lanes.len() * 16);
        let mut workers = Vec::with_capacity(lanes.len());
        let mut lane_inputs = Vec::with_capacity(lanes.len());
        // Spawn every lane before handing out work, so a spawn failure cannot lose items.
        for lane_index in 0..lanes.len() {
            let (lane_sender, lane_receiver) = bounded::<Vec<T>>(1);
            let sender = sender.clone();
            let budget = Arc::clone(&budget);
            let cancellation = cancellation.clone();
            let spawned = thread::Builder::new()
                .name(format!("disk-order-lane-{lane_index}"))
                .spawn(move || {
                    if let Ok(lane) = lane_receiver.recv() {
                        read_lane(lane, config, &budget, &cancellation, &sender);
                    }
                });
            match spawned {
                Ok(handle) => {
                    workers.push(handle);
                    lane_inputs.push(lane_sender);
                }
                Err(error) => {
                    drop(lane_inputs);
                    join_all(workers);
                    return Err(StartError {
                        items: lanes.into_iter().flatten().collect(),
                        error,
                    });
                }
            }
        }
        for (lane, lane_input) in lanes.into_iter().zip(lane_inputs) {
            if lane_input.send(lane).is_err() {
                error!("Disk order lane exited before receiving work");
            }
        }
        Ok(Self {
            receiver: Some(receiver),
            workers,
            cancellation,
            budget,
        })
    }

    fn finished(cancellation: Cancellation, budget: Arc<ByteBudget>) -> Self {
        Self {
            receiver: None,
            workers: Vec::new(),
            cancellation,
            budget,
        }
    }

    /// Yields items as lanes load them, in no guaranteed order. Ends when all lanes are done or stopped.
    /// Drop each item's [`BufferedBytes`] promptly: lanes wait for budget, so hoarding them stalls loading.
    pub fn iter(&self) -> impl Iterator<Item = LoadedItem<T>> + Send + '_ {
        self.receiver.iter().flat_map(Receiver::iter)
    }
}

impl<T> Drop for DiskOrderLoader<T> {
    fn drop(&mut self) {
        self.cancellation.cancelled.store(true, Ordering::Relaxed);
        self.budget.wake_all();
        drop(self.receiver.take());
        join_all(std::mem::take(&mut self.workers));
    }
}

fn join_all(workers: Vec<JoinHandle<()>>) {
    for worker in workers {
        if worker.join().is_err() {
            error!("Disk order lane thread panicked");
        }
    }
}

fn split_into_lanes<T>(items: Vec<T>, lanes: usize) -> Vec<Vec<T>> {
    let lanes = lanes.clamp(1, items.len().max(1));
    let (base, extra) = (items.len() / lanes, items.len() % lanes);
    let mut iter = items.into_iter();
    (0..lanes)
        .map(|lane| iter.by_ref().take(base + usize::from(lane < extra)).collect::<Vec<T>>())
        .filter(|lane| !lane.is_empty())
        .collect()
}
