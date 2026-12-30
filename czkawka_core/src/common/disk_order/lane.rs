use std::{
    collections::VecDeque,
    fs::File,
    io::{self, Read},
    panic::{self, AssertUnwindSafe},
    path::Path,
    sync::{
        Arc, Condvar, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use crossbeam_channel::{SendTimeoutError, Sender};

use super::{BufferedBytes, DiskOrderConfig, DiskOrderItem, FileContents, LoadedItem};

const WAIT_SLICE: Duration = Duration::from_millis(100);
/// Caps open+fadvise syscalls per step when many tiny files are queued.
const MAX_HINTED_FILES: usize = 256;

/// External stop flag plus the loader's own cancellation (set when it is dropped).
#[derive(Clone)]
pub(super) struct Cancellation {
    pub(super) stop_flag: Arc<AtomicBool>,
    pub(super) cancelled: Arc<AtomicBool>,
}

impl Cancellation {
    pub(super) fn is_set(&self) -> bool {
        self.stop_flag.load(Ordering::Relaxed) || self.cancelled.load(Ordering::Relaxed)
    }
}

pub(super) struct ByteBudget {
    used: Mutex<u64>,
    freed: Condvar,
    limit: u64,
}

impl ByteBudget {
    pub(super) fn new(limit: u64) -> Self {
        Self {
            used: Mutex::new(0),
            freed: Condvar::new(),
            limit,
        }
    }

    /// Waits until `amount` fits; an item larger than the whole budget is admitted when nothing else is buffered.
    fn reserve(self: &Arc<Self>, amount: u64, cancellation: &Cancellation) -> Option<Reservation> {
        let mut used = self.used.lock().unwrap_or_else(PoisonError::into_inner);
        if cancellation.is_set() {
            return None;
        }
        while *used > 0 && used.saturating_add(amount) > self.limit {
            if cancellation.is_set() {
                return None;
            }
            used = self
                .freed
                .wait_timeout(used, WAIT_SLICE)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        *used = used.saturating_add(amount);
        Some(Reservation {
            amount,
            budget: Arc::clone(self),
        })
    }

    fn release(&self, amount: u64) {
        let mut used = self.used.lock().unwrap_or_else(PoisonError::into_inner);
        *used = used.saturating_sub(amount);
        self.freed.notify_all();
    }

    pub(super) fn wake_all(&self) {
        let _used = self.used.lock().unwrap_or_else(PoisonError::into_inner);
        self.freed.notify_all();
    }
}

/// Returns its bytes to the budget when dropped, on every path including unwinding.
pub(super) struct Reservation {
    amount: u64,
    budget: Arc<ByteBudget>,
}

impl Drop for Reservation {
    fn drop(&mut self) {
        self.budget.release(self.amount);
    }
}

pub(super) fn read_lane<T: DiskOrderItem>(
    lane: Vec<T>,
    config: DiskOrderConfig,
    budget: &Arc<ByteBudget>,
    cancellation: &Cancellation,
    sender: &Sender<LoadedItem<T>>,
) {
    let mut queue: VecDeque<T> = lane.into();
    let mut readahead = Readahead::new(config.lane_readahead_bytes, config.max_file_size);
    while let Some(item) = queue.pop_front() {
        if cancellation.is_set() {
            return;
        }
        let read = panic::catch_unwind(AssertUnwindSafe(|| {
            readahead.item_taken();
            readahead.fill(&queue, cancellation);
            if cancellation.is_set() {
                return None;
            }
            read_one(item.disk_order_path(), config.max_file_size, budget, cancellation)
        }));
        let contents = match read {
            Ok(Some(contents)) => contents,
            Ok(None) => return, // cancelled while waiting for budget
            Err(_) => FileContents::Failed(io::Error::other("panic while reading file")),
        };
        if !send_until_cancelled(sender, LoadedItem { item, contents }, cancellation) {
            return;
        }
    }
}

fn send_until_cancelled<T>(sender: &Sender<T>, mut message: T, cancellation: &Cancellation) -> bool {
    loop {
        match sender.send_timeout(message, WAIT_SLICE) {
            Ok(()) => return true,
            Err(SendTimeoutError::Disconnected(_)) => return false,
            Err(SendTimeoutError::Timeout(returned)) => {
                if cancellation.is_set() {
                    return false;
                }
                message = returned;
            }
        }
    }
}

/// Reads a file sized from the open handle; never buffers more than was reserved from the budget.
fn read_one(
    path: &Path,
    max_file_size: u64,
    budget: &Arc<ByteBudget>,
    cancellation: &Cancellation,
) -> Option<FileContents> {
    let mut file = match File::open(path) {
        Ok(file) => file,
        Err(e) => return Some(FileContents::Failed(e)),
    };
    let size = match file.metadata() {
        Ok(meta) => meta.len(),
        Err(e) => return Some(FileContents::Failed(e)),
    };
    if size > max_file_size {
        return Some(FileContents::Skipped);
    }
    let reservation = budget.reserve(size, cancellation)?;
    let mut data = Vec::with_capacity(usize::try_from(size).unwrap_or(0));
    if let Err(e) = file.by_ref().take(size.saturating_add(1)).read_to_end(&mut data) {
        return Some(FileContents::Failed(e));
    }
    if data.len() as u64 > size {
        return Some(FileContents::Skipped); // changed while being read; let the consumer load it itself
    }
    Some(FileContents::Loaded(BufferedBytes {
        data,
        _reservation: reservation,
    }))
}

/// Hints upcoming files with `POSIX_FADV_WILLNEED` up to `window_bytes`, from the lane's own thread
/// so btrfs `pid` mirror selection keeps the prefetch I/O on the lane's device.
struct Readahead {
    window_bytes: u64,
    max_file_size: u64,
    /// Bytes hinted for each queued item from the front of the queue, in order.
    hinted: VecDeque<u64>,
    hinted_bytes: u64,
}

impl Readahead {
    fn new(window_bytes: u64, max_file_size: u64) -> Self {
        Self {
            window_bytes,
            max_file_size,
            hinted: VecDeque::new(),
            hinted_bytes: 0,
        }
    }

    fn item_taken(&mut self) {
        if let Some(amount) = self.hinted.pop_front() {
            self.hinted_bytes = self.hinted_bytes.saturating_sub(amount);
        }
    }

    fn fill<T: DiskOrderItem>(&mut self, queue: &VecDeque<T>, cancellation: &Cancellation) {
        while self.hinted_bytes < self.window_bytes && self.hinted.len() < MAX_HINTED_FILES {
            let Some(item) = queue.get(self.hinted.len()) else {
                return;
            };
            if cancellation.is_set() {
                return;
            }
            let size = item.disk_order_size();
            let amount = if size == 0 || size > self.max_file_size {
                0
            } else {
                size.min(self.window_bytes - self.hinted_bytes)
            };
            if amount > 0 {
                hint_willneed(item.disk_order_path(), amount);
            }
            self.hinted.push_back(amount);
            self.hinted_bytes = self.hinted_bytes.saturating_add(amount);
        }
    }
}

#[cfg(target_os = "linux")]
fn hint_willneed(path: &Path, len: u64) {
    use std::os::fd::AsRawFd;
    let Ok(file) = File::open(path) else {
        return;
    };
    let len = libc::off_t::try_from(len).unwrap_or(libc::off_t::MAX);
    // SAFETY: valid fd for the duration of the call; the hint does not touch user memory.
    let rc = unsafe { libc::posix_fadvise(file.as_raw_fd(), 0, len, libc::POSIX_FADV_WILLNEED) };
    if rc != 0 {
        log::trace!("posix_fadvise(WILLNEED) failed for \"{}\": {rc}", path.display());
    }
}

#[cfg(not(target_os = "linux"))]
fn hint_willneed(_path: &Path, _len: u64) {}
