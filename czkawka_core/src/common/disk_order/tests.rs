use std::{
    fs,
    io::Write,
    num::NonZeroUsize,
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicBool, mpsc},
    thread,
    time::Duration,
};

use super::{DiskOrderConfig, DiskOrderItem, DiskOrderLoader, FileContents, split_into_lanes};

struct TestItem(PathBuf, u64);

impl DiskOrderItem for TestItem {
    fn disk_order_path(&self) -> &Path {
        &self.0
    }
    fn disk_order_size(&self) -> u64 {
        self.1
    }
}

fn make_files(dir: &Path, count: usize) -> Vec<TestItem> {
    (0..count)
        .map(|i| {
            let path = dir.join(format!("f{i:03}.bin"));
            let content = vec![i as u8; 1000 + i];
            fs::write(&path, &content).unwrap();
            TestItem(path, content.len() as u64)
        })
        .collect()
}

fn config(lanes: usize, max_file_size: u64) -> DiskOrderConfig {
    DiskOrderConfig::new(NonZeroUsize::new(lanes).unwrap(), max_file_size)
}

fn not_stopped() -> Arc<AtomicBool> {
    Arc::new(AtomicBool::new(false))
}

/// Runs `f` on another thread and fails the test if it does not finish in time.
fn finishes_within(timeout: Duration, f: impl FnOnce() + Send + 'static) {
    let (done_sender, done_receiver) = mpsc::channel();
    thread::spawn(move || {
        f();
        done_sender.send(()).unwrap();
    });
    assert!(
        done_receiver.recv_timeout(timeout).is_ok(),
        "operation did not finish in {timeout:?}"
    );
}

#[test]
fn every_item_is_delivered_once_with_contents() {
    let dir = tempfile::tempdir().unwrap();
    let loader = DiskOrderLoader::start(make_files(dir.path(), 50), config(3, u64::MAX), &not_stopped())
        .ok()
        .unwrap();
    let mut seen: Vec<(PathBuf, usize)> = loader
        .iter()
        .map(|loaded| match loaded.contents {
            FileContents::Loaded(bytes) => (loaded.item.0, bytes.len()),
            _ => panic!("expected loaded contents"),
        })
        .collect();
    seen.sort();
    assert_eq!(seen.len(), 50);
    for (i, (path, len)) in seen.iter().enumerate() {
        assert!(path.ends_with(format!("f{i:03}.bin")));
        assert_eq!(*len, 1000 + i);
    }
}

#[test]
fn oversized_missing_and_grown_files() {
    let dir = tempfile::tempdir().unwrap();
    let mut items = make_files(dir.path(), 2);
    items.push(TestItem(dir.path().join("missing.bin"), 10));
    let grown = dir.path().join("grown.bin");
    fs::File::create(&grown).unwrap().write_all(&[7; 5000]).unwrap();
    items.push(TestItem(grown, 10)); // traversal saw 10 bytes, the file now exceeds the limit
    let mut cfg = config(2, 1001);
    cfg.max_buffered_bytes = 1; // one file at a time, must not deadlock
    let loader = DiskOrderLoader::start(items, cfg, &not_stopped()).ok().unwrap();
    let (mut loaded, mut skipped, mut failed) = (0, 0, 0);
    for item in loader.iter() {
        match item.contents {
            FileContents::Loaded(bytes) => {
                assert!(bytes.len() <= 1001);
                loaded += 1;
            }
            FileContents::Skipped => skipped += 1,
            FileContents::Failed(_) => failed += 1,
        }
    }
    assert_eq!((loaded, skipped, failed), (2, 1, 1));
}

#[test]
fn empty_input_and_more_lanes_than_items() {
    let loader = DiskOrderLoader::<TestItem>::start(Vec::new(), config(8, u64::MAX), &not_stopped())
        .ok()
        .unwrap();
    assert_eq!(loader.iter().count(), 0);

    let dir = tempfile::tempdir().unwrap();
    let loader = DiskOrderLoader::start(make_files(dir.path(), 3), config(64, u64::MAX), &not_stopped())
        .ok()
        .unwrap();
    assert_eq!(loader.iter().count(), 3);
}

#[test]
fn stop_flag_set_before_start_yields_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let stopped = Arc::new(AtomicBool::new(true));
    let loader = DiskOrderLoader::start(make_files(dir.path(), 10), config(2, u64::MAX), &stopped)
        .ok()
        .unwrap();
    assert_eq!(loader.iter().count(), 0);
}

#[test]
fn stop_flag_mid_load_terminates() {
    let dir = tempfile::tempdir().unwrap();
    let items = make_files(dir.path(), 200);
    finishes_within(Duration::from_secs(10), move || {
        let stop = not_stopped();
        let mut cfg = config(2, u64::MAX);
        cfg.max_buffered_bytes = 1;
        let loader = DiskOrderLoader::start(items, cfg, &stop).ok().unwrap();
        let mut received = 0;
        for _item in loader.iter() {
            received += 1;
            if received == 5 {
                stop.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        }
        assert!(received < 200);
        drop(dir);
    });
}

#[test]
fn dropping_loader_with_full_budget_does_not_hang() {
    let dir = tempfile::tempdir().unwrap();
    let items = make_files(dir.path(), 100);
    finishes_within(Duration::from_secs(10), move || {
        let mut cfg = config(2, u64::MAX);
        cfg.max_buffered_bytes = 1;
        let loader = DiskOrderLoader::start(items, cfg, &not_stopped()).ok().unwrap();
        let first = loader.iter().next();
        assert!(first.is_some());
        drop(loader); // lanes are blocked on budget and channel while `first` still holds bytes
        drop(first);
        drop(dir);
    });
}

#[test]
fn lanes_cover_all_items() {
    let lanes = split_into_lanes((0..10).collect::<Vec<_>>(), 3);
    assert_eq!(lanes.len(), 3);
    assert_eq!(lanes.concat(), (0..10).collect::<Vec<_>>());
    let uneven = split_into_lanes((0..9).collect::<Vec<_>>(), 4);
    assert_eq!(uneven.iter().map(Vec::len).collect::<Vec<_>>(), vec![3, 2, 2, 2]);
    assert_eq!(uneven.concat(), (0..9).collect::<Vec<_>>());
    assert_eq!(split_into_lanes((0..2).collect::<Vec<_>>(), 5).len(), 2);
}
