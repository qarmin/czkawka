use std::{sync::Mutex, thread};

use log::debug;

use crate::common::consts::DEFAULT_WORKER_THREAD_SIZE;

static NUMBER_OF_THREADS: std::sync::LazyLock<Mutex<Option<usize>>> = std::sync::LazyLock::new(|| Mutex::new(None));
static ALL_AVAILABLE_THREADS: std::sync::LazyLock<Mutex<Option<usize>>> = std::sync::LazyLock::new(|| Mutex::new(None));

pub fn get_number_of_threads() -> usize {
    let data = NUMBER_OF_THREADS
        .lock()
        .expect("Cannot fail")
        .expect("Should be set before get");
    if data >= 1 { data } else { get_all_available_threads() }
}

pub fn get_all_available_threads() -> usize {
    let mut available_threads = ALL_AVAILABLE_THREADS.lock().expect("Cannot fail");

    if let Some(available_threads) = *available_threads {
        available_threads
    } else {
        let threads = thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get);
        *available_threads = Some(threads);
        threads
    }
}

pub fn set_number_of_threads(thread_number: usize) {
    *NUMBER_OF_THREADS.lock().expect("Cannot fail") = Some(thread_number);

    let additional_message = if thread_number == 0 {
        format!(
            " (0 - means that all available threads will be used({}))",
            thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get)
        )
    } else {
        String::new()
    };
    debug!("Number of threads set to {thread_number}{additional_message}");

    // The global pool can be built once; one that was already used (lazily created by any rayon call) keeps its size.
    if let Err(error) = rayon::ThreadPoolBuilder::new()
        .num_threads(get_number_of_threads())
        .stack_size(DEFAULT_WORKER_THREAD_SIZE)
        .build_global()
    {
        log::warn!("Cannot set number of threads, the thread pool already exists: {error}");
    }
}

/// Walking the disk waits for the disk, so it has a pool of its own: hashing or decoding in the global pool cannot hold
/// it back, and it does not hold them back.
static TRAVERSAL_POOL: std::sync::LazyLock<rayon::ThreadPool> = std::sync::LazyLock::new(|| {
    let configured = *NUMBER_OF_THREADS.lock().expect("Cannot fail");
    let threads = configured
        .filter(|number| *number >= 1)
        .unwrap_or_else(get_all_available_threads);
    rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .stack_size(DEFAULT_WORKER_THREAD_SIZE)
        .thread_name(|index| format!("czkawka-traversal-{index}"))
        .build()
        .expect("Cannot start the threads that walk the disk")
});

pub fn traversal_pool() -> &'static rayon::ThreadPool {
    &TRAVERSAL_POOL
}
