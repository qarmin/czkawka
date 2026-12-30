use std::{
    path::Path,
    sync::{Arc, atomic::AtomicBool},
};

use audia::{
    Cancel, Control, ErrorKind, FileSource,
    check::{CheckOptions, Verdict, check},
};

const NOT_RECOGNIZED: &str = "file not recognized";

#[derive(Debug)]
pub enum AudioCheckError {
    UnsupportedCodec,
    Other(String),
}

pub fn parse_audio_file(path: &Path, stop_flag: &Arc<AtomicBool>) -> Result<Option<()>, AudioCheckError> {
    let options = CheckOptions {
        control: Control {
            cancel: Cancel::from_flag(Arc::clone(stop_flag)),
            ..Control::default()
        },
        // The first problem is enough to call a file broken.
        stop_early: true,
        ..CheckOptions::default()
    };
    let report = match FileSource::open(path).and_then(|source| check(source, &options)) {
        Ok(report) => report,
        Err(e) if e.kind() == ErrorKind::Cancelled => return Ok(None),
        Err(e)
            if matches!(
                e.kind(),
                ErrorKind::UnknownFormat | ErrorKind::Damaged | ErrorKind::Truncated
            ) =>
        {
            return Err(AudioCheckError::Other(e.to_string()));
        }
        Err(_) => return Err(AudioCheckError::UnsupportedCodec),
    };
    match report.verdict {
        Verdict::Intact => Ok(Some(())),
        Verdict::Unsupported if report.is_unrecognized() => Err(AudioCheckError::Other(NOT_RECOGNIZED.to_string())),
        Verdict::Unsupported => Err(AudioCheckError::UnsupportedCodec),
        Verdict::Damaged => Err(AudioCheckError::Other(
            report
                .problems
                .listed()
                .first()
                .map_or_else(|| "damaged audio".to_string(), ToString::to_string),
        )),
    }
}
