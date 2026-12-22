//! `--capture DIR`: what a session of the real window did, for finding slow spots afterwards without watching it. Every
//! message the application handled (what was clicked, typed or finished in the background) goes to `messages.tsv` with
//! the time since the start and how long `update` took; every frame the window showed goes to `frames.jsonl` with the
//! time of each stage. `just perf-window` drives the window while it records.

use std::{
    fmt::{self, Debug, Write as _},
    fs::{self, File},
    io::{self, LineWriter, Write},
    path::Path,
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

use zelazo::shell::FrameRecord;

/// A message longer than this is cut: a finished scan holds every row.
const MESSAGE_CHARS: usize = 200;

static CAPTURE: OnceLock<Capture> = OnceLock::new();

struct Capture {
    started: Instant,
    messages: Mutex<LineWriter<File>>,
    frames: Mutex<LineWriter<File>>,
}

struct Limited {
    text: String,
    left: usize,
}

impl fmt::Write for Limited {
    fn write_str(&mut self, part: &str) -> fmt::Result {
        let take = part.chars().take(self.left).collect::<String>();
        self.left -= take.chars().count();
        self.text.push_str(&take);
        if take.len() < part.len() {
            Err(fmt::Error)
        } else {
            Ok(())
        }
    }
}

/// Starts writing into `dir` (made when missing); the command line goes to `meta.txt`.
pub fn start(dir: &Path, args: &[String]) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    fs::write(dir.join("meta.txt"), format!("{}\n", args.join(" ")))?;
    let mut messages = LineWriter::new(File::create(dir.join("messages.tsv"))?);
    writeln!(messages, "at_ms\tupdate_us\tmessage")?;
    let capture = Capture {
        started: Instant::now(),
        messages: Mutex::new(messages),
        frames: Mutex::new(LineWriter::new(File::create(dir.join("frames.jsonl"))?)),
    };
    CAPTURE
        .set(capture)
        .map_err(|_| io::Error::other("a capture already runs"))
}

/// Writes the line of one handled message when dropped, so that every way out of `update` is timed.
pub struct Handled {
    text: String,
    started: Instant,
}

/// The message as one line of text, timed until the guard is dropped; `None` when nothing is captured or the message
/// is too frequent to be of use.
pub fn handling(msg: &impl Debug, skip: bool) -> Option<Handled> {
    CAPTURE.get()?;
    if skip {
        return None;
    }
    let mut limited = Limited {
        text: String::new(),
        left: MESSAGE_CHARS,
    };
    if write!(limited, "{msg:?}").is_err() {
        limited.text.push_str("...");
    }
    Some(Handled {
        text: limited.text.replace(['\n', '\t'], " "),
        started: Instant::now(),
    })
}

impl Drop for Handled {
    fn drop(&mut self) {
        let Some(capture) = CAPTURE.get() else {
            return;
        };
        let at = capture.started.elapsed().as_millis();
        if let Ok(mut file) = capture.messages.lock() {
            drop(writeln!(
                file,
                "{at}\t{}\t{}",
                self.started.elapsed().as_micros(),
                self.text
            ));
        }
    }
}

/// Handed to the window as its slow frame report with a threshold of nothing, so that every frame is written.
pub fn frame(record: &FrameRecord, total: Duration) {
    let Some(capture) = CAPTURE.get() else {
        return;
    };
    let at = capture.started.elapsed().as_millis();
    let Ok(record) = serde_json::to_string(record) else {
        return;
    };
    if let Ok(mut file) = capture.frames.lock() {
        drop(writeln!(
            file,
            "{{\"wall_ms\":{at},\"total_us\":{},\"frame\":{record}}}",
            total.as_micros()
        ));
    }
}
