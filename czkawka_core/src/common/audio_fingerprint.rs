use std::{
    path::Path,
    sync::{Arc, atomic::AtomicBool},
    time::Duration,
};

use audia::{
    Cancel, Control, ErrorKind, FileSource, ReaderOptions,
    fingerprint::{CompareOptions, Fingerprint, FingerprintOptions, Match, analyze, compare},
};
use log::error;

use crate::common::create_crash_message;

const UNSUPPORTED_FORMAT: &str = "unsupported format";

/// Compute a Chromaprint fingerprint for the first audio track found in `path`.
///
/// Works for both pure audio files and video containers.
///
/// Returns:
/// - `Ok(Some((fingerprint, duration_seconds)))` on success; the fingerprint is empty for silent or too short sound
/// - `Ok(None)` if the stop flag was raised during processing
/// - `Err(message)` on processing failure or if no audio track is found
pub(crate) fn calc_fingerprint_and_duration<P: AsRef<Path>>(
    path: P,
    stop_flag: &Arc<AtomicBool>,
) -> Result<Option<(Fingerprint, u32)>, String> {
    let path = path.as_ref().to_path_buf();
    std::panic::catch_unwind(|| fingerprint_file(&path, stop_flag)).unwrap_or_else(|_| {
        let message = create_crash_message("Aldio", &path.to_string_lossy(), "https://github.com/qarmin/audia");
        error!("{message}");
        Err(message)
    })
}

fn fingerprint_file(path: &Path, stop_flag: &Arc<AtomicBool>) -> Result<Option<(Fingerprint, u32)>, String> {
    let to_message = |e: &audia::Error| {
        if e.kind() == ErrorKind::UnknownFormat {
            UNSUPPORTED_FORMAT.to_string()
        } else {
            e.to_string()
        }
    };
    let options = FingerprintOptions {
        reader: ReaderOptions {
            control: Control {
                cancel: Cancel::from_flag(Arc::clone(stop_flag)),
                ..Control::default()
            },
            ..ReaderOptions::default()
        },
        ..FingerprintOptions::default()
    };
    let analysis = match FileSource::open(path).and_then(|source| analyze(source, &options)) {
        Ok(analysis) => analysis,
        Err(e) if e.kind() == ErrorKind::Cancelled => return Ok(None),
        Err(e) => return Err(to_message(&e)),
    };
    if analysis.duration.is_zero() {
        return Err("no audio frames decoded".to_string());
    }
    let duration_seconds = analysis.duration.as_secs() as u32;
    if analysis.is_silent() {
        // Cached with an empty fingerprint so the file is not decoded again, yet excluded from comparisons.
        return Ok(Some((Fingerprint::default(), duration_seconds)));
    }
    Ok(Some((analysis.fingerprint, duration_seconds)))
}

/// Parts that both fingerprints have in common, at least `min_duration_seconds` long and differing by at most `max_difference` bits of 32 on average.
pub(crate) fn matching_segments(
    first: &Fingerprint,
    second: &Fingerprint,
    min_duration_seconds: f32,
    max_difference: f64,
) -> Result<Vec<Match>, String> {
    let options = CompareOptions {
        min_duration: Duration::from_secs_f32(min_duration_seconds.max(0.0)),
        max_difference: max_difference as f32,
        is_whole_part_limited: true,
        ..CompareOptions::default()
    };
    compare(first, second, &options).map_err(|e| e.to_string())
}
