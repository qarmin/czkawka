//! The repair of `vidia`, as one strategy for every container it reads.
//!
//! It checks the file, leaves out packets that are cut off or do not decode together with the pictures predicted from
//! them, and writes the rest into a new file of the same container. Where the index is lost it finds the pictures one
//! by one, and a healthy file from the same source (a reference) gives it the description of the video.

use std::io::BufWriter;

use vidia::{
    Limits,
    repair::{Method, Outcome, Reference, RepairOptions, repair},
};

use super::video::{self, control, video_error};
use crate::{
    candidate::{Candidate, Fidelity, Payload, Score},
    engine::{RepairContext, Strategy},
    error::{FixerError, Result},
    mode::Capabilities,
};

pub struct VidiaRepair {
    pub name: &'static str,
    pub suffix: &'static str,
}

impl VidiaRepair {
    fn temp_output(&self) -> Result<tempfile::NamedTempFile> {
        tempfile::Builder::new()
            .prefix("file_fixer-")
            .suffix(self.suffix)
            .tempfile()
            .map_err(|error| FixerError::write("<temp>", error))
    }

    fn references(ctx: &RepairContext<'_>) -> Vec<Option<Reference>> {
        let mut found: Vec<Option<Reference>> = ctx
            .references
            .iter()
            .filter_map(|path| {
                let file = video::open(path).ok()?;
                Some(Reference::new(&file, Limits::default()).ok())
            })
            .collect();
        found.push(None);
        found
    }
}

impl Strategy for VidiaRepair {
    fn name(&self) -> &str {
        self.name
    }

    fn requires(&self) -> Capabilities {
        Capabilities {
            truncate: true,
            ..Capabilities::NONE
        }
    }

    fn run(&self, ctx: &RepairContext<'_>) -> Result<Option<Candidate>> {
        let mut best: Option<Candidate> = None;
        let variants: Vec<(Option<Reference>, bool)> = Self::references(ctx)
            .into_iter()
            .flat_map(|reference| [(reference.clone(), false), (reference, true)])
            .collect();
        for (reference, keep_damaged) in variants {
            if ctx.should_stop() {
                break;
            }
            if keep_damaged && !ctx.capabilities.guess {
                ctx.decline(Capabilities {
                    guess: true,
                    ..Capabilities::NONE
                });
                continue;
            }
            let options = RepairOptions {
                control: control(),
                reference,
                only_whole: !keep_damaged,
                ..RepairOptions::default()
            };
            let outcome = repair(ctx.data, &options).map_err(|error| video_error("repairing the file", &error))?;
            let Outcome::Repaired(repaired) = outcome else {
                continue;
            };

            let output = self.temp_output()?;
            let mut writer = BufWriter::new(
                std::fs::File::create(output.path()).map_err(|error| FixerError::write(output.path(), error))?,
            );
            repaired
                .output
                .write_to(&mut writer)
                .and_then(|()| std::io::Write::flush(&mut writer))
                .map_err(|error| FixerError::write(output.path(), error))?;
            drop(writer);

            let report = video::decode_report(output.path())?;
            if report.frames == 0 {
                continue;
            }
            let guessed = keep_damaged || matches!(repaired.method, Method::IndexRebuilt | Method::HeadersFound);
            if guessed && !ctx.capabilities.guess {
                ctx.decline(Capabilities {
                    guess: true,
                    ..Capabilities::NONE
                });
                continue;
            }
            let total = (repaired.frames_lost == 0 && repaired.verified && !guessed).then_some(report.frames);
            let candidate = Candidate {
                strategy: self.name.to_string(),
                data: Payload::TempFile(output.into_temp_path()),
                score: Score {
                    content_recovered: report.frames,
                    content_total: total,
                    decoder_errors: report.errors,
                    decodes_cleanly: report.is_clean(),
                    streams_complete: repaired.sound_lost.is_none_or(|lost| lost == 0),
                },
                fidelity: if guessed {
                    Fidelity::Reconstructed
                } else {
                    Fidelity::Lossless
                },
                reconstructed: if guessed {
                    std::iter::once(0..report.frames).collect()
                } else {
                    Vec::new()
                },
            };
            if best
                .as_ref()
                .is_none_or(|current| candidate.score.content_recovered > current.score.content_recovered)
            {
                best = Some(candidate);
            }
        }
        Ok(best)
    }
}
