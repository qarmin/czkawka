//! One thread for the whole application that frees what is too big to free on the window's thread: the millions of
//! names of a File Search table take seconds to drop one by one.

use std::{
    any::Any,
    ops::Deref,
    sync::{
        Arc, Mutex, OnceLock,
        mpsc::{Sender, channel},
    },
};

type Garbage = Box<dyn Any + Send>;

static REAPER: OnceLock<Sender<Garbage>> = OnceLock::new();

fn sender() -> &'static Sender<Garbage> {
    REAPER.get_or_init(|| {
        let (sender, receiver) = channel::<Garbage>();
        // Without the thread the receiver is gone and `discard` drops in place.
        drop(std::thread::Builder::new().name("reaper".to_owned()).spawn(move || {
            for garbage in receiver {
                drop(garbage);
            }
        }));
        sender
    })
}

/// Drops `value` on the reaper thread (here when there is none).
pub fn discard<T: Send + 'static>(value: T) {
    if let Err(failed) = sender().send(Box::new(value)) {
        drop(failed);
    }
}

/// A value that is dropped on the reaper thread, wherever its last owner lets go of it.
#[derive(Debug)]
pub struct Reaped<T: Send + 'static>(Option<T>);

impl<T: Send + 'static> Reaped<T> {
    pub const fn new(value: T) -> Self {
        Self(Some(value))
    }
}

impl<T: Send + 'static> Deref for Reaped<T> {
    type Target = T;

    fn deref(&self) -> &T {
        match &self.0 {
            Some(value) => value,
            None => unreachable!("a value is taken only by the drop"),
        }
    }
}

impl<T: Send + 'static> std::ops::DerefMut for Reaped<T> {
    fn deref_mut(&mut self) -> &mut T {
        match &mut self.0 {
            Some(value) => value,
            None => unreachable!("a value is taken only by the drop"),
        }
    }
}

impl<T: Send + 'static> Drop for Reaped<T> {
    fn drop(&mut self) {
        if let Some(value) = self.0.take() {
            discard(value);
        }
    }
}

/// A big message payload that is moved to its receiver once: copies of the message (the log of the runtime keeps
/// one) share the cell and never copy the payload.
pub struct Handoff<T>(Arc<Mutex<Option<T>>>);

impl<T> Handoff<T> {
    pub fn new(value: T) -> Self {
        Self(Arc::new(Mutex::new(Some(value))))
    }

    /// The payload the first time it is asked for, `None` after.
    pub fn take(&self) -> Option<T> {
        self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take()
    }
}

impl<T> Clone for Handoff<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<T> PartialEq for Handoff<T> {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl<T> std::fmt::Debug for Handoff<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Handoff")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reaped_value_is_dropped_off_this_thread() {
        struct Marker(Sender<std::thread::ThreadId>);
        impl Drop for Marker {
            fn drop(&mut self) {
                let _ = self.0.send(std::thread::current().id());
            }
        }
        let (sender, receiver) = channel();
        drop(Reaped::new(Marker(sender)));
        let dropped_on = receiver.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
        assert_ne!(dropped_on, std::thread::current().id());
    }

    #[test]
    fn a_handoff_gives_its_payload_to_the_first_taker_only() {
        let first = Handoff::new(vec![1, 2, 3]);
        let copy = first.clone();
        assert_eq!(copy.take(), Some(vec![1, 2, 3]));
        assert_eq!(first.take(), None);
    }
}
