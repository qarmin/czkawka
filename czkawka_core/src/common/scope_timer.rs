use std::time::Instant;

use log::Level;

/// Logs `message` when created and `message: Done in <time>` when dropped, so every exit of a function (return, `?`, panic) is timed.
#[must_use = "the timer logs when it is dropped, bind it to a variable"]
pub struct ScopeTimer {
    message: &'static str,
    level: Level,
    start: Instant,
}

impl ScopeTimer {
    pub fn new(level: Level, message: &'static str) -> Self {
        log::log!(level, "{message}");
        Self {
            message,
            level,
            start: Instant::now(),
        }
    }

    pub fn debug(message: &'static str) -> Self {
        Self::new(Level::Debug, message)
    }

    pub fn info(message: &'static str) -> Self {
        Self::new(Level::Info, message)
    }
}

impl Drop for ScopeTimer {
    fn drop(&mut self) {
        log::log!(self.level, "{}: Done in {:.2?}", self.message, self.start.elapsed());
    }
}
