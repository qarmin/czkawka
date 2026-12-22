//! Searching the parameter set fields a wrong reference gets wrong.
//!
//! A reference from another recording usually matches in profile and entropy coder but not in
//! the picture size, the width of `frame_num`, the picture order coding or the reference list
//! sizes. The scanner cannot tell: slices parse either way and the decoder fills the picture
//! with concealment or garbage. The settings that decode the opening units with the fewest
//! complaints win.

use rayon::prelude::*;

use super::{
    mp4_boxes,
    mp4_picture_size::{self, PictureSize},
    mp4_profile::{Profile, VideoCodec},
    mp4_rebuild::fit,
    mp4_scan, mp4_variants,
    mp4_variants::{Layout, ListSizes, PictureSet},
    video,
};
use crate::engine::RepairContext;

/// Units decoded per candidate when searching.
const PROBE_UNITS: usize = 60;
/// Frames a probe must decode without complaint before the settings are believed; wrong settings
/// can also fail silently after a handful of pictures.
const CLEAN_PROBE_FRAMES: u64 = 20;
/// Rounds of coordinate descent over the fields.
const PASSES: usize = 2;
/// Media data scanned per candidate; it is rescanned because the scan itself depends on them.
const PROBE_PREFIX: usize = 2 << 20;

/// The picture parameter set choices that change how slice data is decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PictureChoices {
    lists: ListSizes,
    init_qp_minus26: i32,
    cabac: bool,
    transform_8x8: bool,
}

impl PictureChoices {
    fn of(set: &PictureSet) -> Self {
        Self {
            lists: set.lists,
            init_qp_minus26: set.init_qp_minus26,
            cabac: set.cabac,
            transform_8x8: set.high_profile.is_some_and(|(transform_8x8, _)| transform_8x8),
        }
    }

    fn applied_to(self, mut set: PictureSet) -> PictureSet {
        set.lists = self.lists;
        set.init_qp_minus26 = self.init_qp_minus26;
        set.cabac = self.cabac;
        let chroma_offset = set.high_profile.map_or(set.chroma_qp_offset, |(_, offset)| offset);
        set.high_profile =
            (self.transform_8x8 || set.high_profile.is_some()).then_some((self.transform_8x8, chroma_offset));
        set
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Settings {
    size: PictureSize,
    layout: Layout,
    picture: PictureChoices,
}

#[derive(Clone, Copy)]
enum Stage {
    SizeAndQp,
    Size,
    ListSizes,
    HeaderBits,
    ReferenceFrames,
    InitQp,
    Entropy,
    Transform8x8,
}

impl Stage {
    const ALL: [Self; 8] = [
        Self::SizeAndQp,
        Self::Size,
        Self::ListSizes,
        Self::HeaderBits,
        Self::ReferenceFrames,
        Self::InitQp,
        Self::Entropy,
        Self::Transform8x8,
    ];

    fn variants(self, current: Settings) -> Vec<Settings> {
        match self {
            Self::SizeAndQp => mp4_picture_size::candidate_sizes(current.size)
                .flat_map(|size| {
                    QP_RANGE.map(move |qp| {
                        Settings { size, ..current }.with_picture(|picture| PictureChoices {
                            init_qp_minus26: qp - QP_BASE,
                            ..picture
                        })
                    })
                })
                .collect(),
            Self::Size => mp4_picture_size::candidate_sizes(current.size)
                .map(|size| Settings { size, ..current })
                .collect(),
            Self::ListSizes => mp4_variants::list_size_variants(current.picture.lists)
                .map(|lists| current.with_picture(|picture| PictureChoices { lists, ..picture }))
                .collect(),
            Self::InitQp => QP_RANGE
                .map(|qp| {
                    current.with_picture(|picture| PictureChoices {
                        init_qp_minus26: qp - QP_BASE,
                        ..picture
                    })
                })
                .collect(),
            Self::Entropy => vec![current.with_picture(|picture| PictureChoices {
                cabac: !picture.cabac,
                ..picture
            })],
            Self::Transform8x8 => {
                vec![current.with_picture(|picture| PictureChoices {
                    transform_8x8: !picture.transform_8x8,
                    ..picture
                })]
            }
            Self::HeaderBits => mp4_variants::header_layouts(current.layout)
                .map(|layout| Settings { layout, ..current })
                .collect(),
            Self::ReferenceFrames => mp4_variants::reference_count_layouts(current.layout)
                .map(|layout| Settings { layout, ..current })
                .collect(),
        }
    }
}

impl Settings {
    fn with_picture(self, change: impl FnOnce(PictureChoices) -> PictureChoices) -> Self {
        Self {
            picture: change(self.picture),
            ..self
        }
    }
}

const QP_RANGE: std::ops::RangeInclusive<i32> = 0..=51;
const QP_BASE: i32 = 26;

/// Every quantiser, those nearest the current one first: CAVLC streams decode without a complaint
/// at any quantiser, so the order decides which of the equally clean ones is kept.
fn qps_nearest_first(current: Settings) -> Vec<i32> {
    let prior = current.picture.init_qp_minus26 + QP_BASE;
    let mut qps: Vec<i32> = QP_RANGE.collect();
    qps.sort_by_key(|qp| (qp - prior).abs());
    qps
}

fn is_clean(fit: (u64, i64)) -> bool {
    fit.1 == 0 && fit.0 >= CLEAN_PROBE_FRAMES
}

type Probed = ((u64, i64), Settings);

/// A picture wide and tall enough for any real one: decoding the first keyframe at this size, the
/// first error lands on the real row width.
/// Tall enough for 4,000 pixel wide pictures of any aspect ratio: the data always ends first.
const TALL_PROBE_HEIGHT: u32 = 4320;
const GRID_PROBE_SIZE: PictureSize = PictureSize {
    width: 3840,
    height: 2160,
};
/// Errors this close to the left edge are a desynchronised parse, not a row end.
const MIN_GRID_COLUMNS: u32 = 4;

/// The macroblock column of the first error that most of the votes name, the nearest quantiser winning a tie.
///
/// A single vote is enough: a CABAC stream only parses with the right quantiser, so often only
/// one of them reports anything, and a wrong width costs a few probes, not a wrong repair.
fn consensus_columns(votes: &[(i32, u32)]) -> Option<(i32, u32)> {
    let mut counts: Vec<(u32, usize)> = Vec::new();
    for &(_, columns) in votes.iter().filter(|&&(_, columns)| columns >= MIN_GRID_COLUMNS) {
        match counts.iter_mut().find(|(known, _)| *known == columns) {
            Some((_, count)) => *count += 1,
            None => counts.push((columns, 1)),
        }
    }
    let (columns, _) = counts.into_iter().rev().max_by_key(|&(_, count)| count)?;
    votes.iter().copied().find(|&(_, voted)| voted == columns)
}

/// The macroblock column of the first error of a wide first picture, which is the real width.
fn columns_of(report: &video::FirstPicture) -> Option<u32> {
    match report.error_at? {
        (columns @ 1.., 0) => Some(columns),
        _ => None,
    }
}

/// The whole-macroblock size a first picture of the real width but too tall implies: the data
/// filled every macroblock but the concealed ones.
fn size_from_concealment(columns: u32, tall: PictureSize, report: &video::FirstPicture) -> Option<PictureSize> {
    let rows_probed = tall.height.div_ceil(mp4_picture_size::MACROBLOCK);
    let total = (columns * rows_probed).checked_sub(report.concealed_macroblocks)?;
    (total > 0 && total % columns == 0).then(|| PictureSize {
        width: columns * mp4_picture_size::MACROBLOCK,
        height: total / columns * mp4_picture_size::MACROBLOCK,
    })
}

/// Searches picture size and quantiser together without spending the time budget on sizes nobody
/// uses: sizes are tried in order of how common they are, each against every quantiser, until one
/// decodes cleanly. A smaller picture than the real one can also decode cleanly while a larger
/// one always conceals, so the sizes above the first clean one are then probed with that
/// quantiser to find the largest clean size.
fn size_and_qp_search(
    current: Settings,
    probe: &(impl Fn(Settings) -> Option<Probed> + Sync),
    grid_probe: &(impl Fn(Settings) -> Option<video::FirstPicture> + Sync),
    stopped: &(impl Fn() -> bool + Sync),
) -> Vec<Probed> {
    let with = |size: PictureSize, qp: i32| {
        Settings { size, ..current }.with_picture(|picture| PictureChoices {
            init_qp_minus26: qp - QP_BASE,
            ..picture
        })
    };
    let mut found = Vec::new();
    let mut clean = None;
    let votes: Vec<(i32, u32)> = qps_nearest_first(current)
        .into_par_iter()
        .filter_map(|qp| Some((qp, columns_of(&grid_probe(with(GRID_PROBE_SIZE, qp))?)?)))
        .collect();
    let measured = consensus_columns(&votes).and_then(|(qp, error_column)| {
        // The first error shows up a few macroblocks past the real row width at most, so the
        // widest width that decodes with nothing but the missing tail concealed is the real one.
        (2..=error_column)
            .into_par_iter()
            .filter_map(|columns| {
                let tall = PictureSize {
                    width: columns * mp4_picture_size::MACROBLOCK,
                    height: TALL_PROBE_HEIGHT,
                };
                let report = grid_probe(with(tall, qp))?;
                (report.error_at.is_none()).then(|| size_from_concealment(columns, tall, &report))?
            })
            .collect::<Vec<_>>()
            .into_iter()
            .max_by_key(|size| size.width)
    });
    let mut sizes: Vec<PictureSize> = mp4_picture_size::candidate_sizes(current.size).collect();
    let mut measured_sizes = sizes.len();
    if let Some(measured) = measured {
        // A listed size with the measured grid keeps its crop, which the measurement cannot know.
        let (same_grid, others): (Vec<_>, Vec<_>) = sizes
            .into_iter()
            .partition(|size| size.macroblock_grid() == measured.macroblock_grid());
        measured_sizes = if same_grid.is_empty() { 1 } else { same_grid.len() };
        sizes = if same_grid.is_empty() {
            vec![measured]
        } else {
            same_grid
        };
        sizes.extend(others);
    }
    for (index, size) in sizes.into_iter().enumerate() {
        if stopped() {
            return found;
        }
        // The measurement is believed first: the other sizes get one probe each, not every quantiser.
        let qps = if index < measured_sizes {
            qps_nearest_first(current)
        } else {
            vec![current.picture.init_qp_minus26 + QP_BASE]
        };
        let results: Vec<Probed> = qps.into_par_iter().filter_map(|qp| probe(with(size, qp))).collect();
        let hit = results.iter().find(|(fit, _)| is_clean(*fit)).copied();
        found.extend(results);
        if let Some((_, settings)) = hit {
            clean = Some(settings);
            break;
        }
    }
    let Some(hit) = clean else {
        return found;
    };
    if measured.is_some_and(|size| size.macroblock_grid() == hit.size.macroblock_grid()) {
        return found;
    }
    let floor = hit.size.macroblocks();
    let larger: Vec<_> = mp4_picture_size::candidate_sizes(hit.size)
        .filter(|size| size.macroblocks() > floor)
        .map(|size| Settings { size, ..hit })
        .collect();
    found.extend(larger.into_par_iter().filter_map(probe).collect::<Vec<_>>());
    found
}

/// The profile with the settings that decode best, `None` when the declared ones are already the best found.
///
/// `guessed` marks parameter sets made up from encoder options, where size and quantiser are both
/// unknown: wrong in either, nothing decodes, so no single-field search can make progress and the
/// two are searched together first.
pub fn refine(
    ctx: &RepairContext<'_>,
    mdat: &mp4_boxes::BoxHeader,
    profile: &Profile,
    guessed: bool,
) -> Option<Profile> {
    if profile.codec != VideoCodec::H264 {
        return None;
    }
    let sps = profile.sequence_parameter_sets.first()?;
    let pps = profile.picture_parameter_sets.first()?;
    let declared_set = PictureSet::parse(pps)?;
    let declared = Settings {
        size: mp4_picture_size::size_of(sps)?,
        layout: mp4_variants::layout_of(sps)?,
        picture: PictureChoices::of(&declared_set),
    };
    let region = mdat.payload.start..mdat.payload.end.min(mdat.payload.start + PROBE_PREFIX);

    let variant_of = |settings: Settings| -> Option<Profile> {
        let mut variant = profile.clone();
        let sized = mp4_picture_size::with_size(sps, settings.size)?;
        *variant.sequence_parameter_sets.first_mut()? = mp4_variants::with_layout(&sized, settings.layout)?;
        *variant.picture_parameter_sets.first_mut()? = settings.picture.applied_to(declared_set).to_unit(*pps.first()?);
        Some(variant)
    };
    let probe = |settings: Settings| -> Option<((u64, i64), Settings)> {
        if ctx.should_stop() {
            return None;
        }
        let _scan_deadline = mp4_scan::ScanDeadline::install(ctx.deadline());
        let variant = variant_of(settings)?;
        let mut report = mp4_scan::scan(ctx.data, region.clone(), &variant);
        report.units.truncate(PROBE_UNITS);
        let elementary = tempfile::Builder::new().suffix(".h264").tempfile().ok()?;
        let mut writer = std::io::BufWriter::new(&elementary);
        mp4_scan::write_annex_b(ctx.data, &report, &variant, &mut writer).ok()?;
        drop(writer);
        let decoded = video::decode_report(elementary.path()).ok()?;
        (decoded.frames > 0).then(|| (fit(&decoded), settings))
    };

    let grid_probe = |settings: Settings| -> Option<video::FirstPicture> {
        if ctx.should_stop() {
            return None;
        }
        let _scan_deadline = mp4_scan::ScanDeadline::install(ctx.deadline());
        let variant = variant_of(settings)?;
        let mut report = mp4_scan::scan(ctx.data, region.clone(), &variant);
        let first_picture_units = report
            .units
            .iter()
            .take_while(|unit| !unit.is_slice() || unit.is_keyframe())
            .count();
        report.units.truncate(first_picture_units);
        let elementary = tempfile::Builder::new().suffix(".h264").tempfile().ok()?;
        let mut writer = std::io::BufWriter::new(&elementary);
        mp4_scan::write_annex_b(ctx.data, &report, &variant, &mut writer).ok()?;
        drop(writer);
        video::first_picture(elementary.path()).ok()
    };

    let mut current = declared;
    let mut best_fit = probe(declared)?.0;
    let baseline = best_fit;
    // Coordinate descent: the fields interact (a wrong size ruins every layout probe), so no
    // single order is right, but each pass can only improve and a clean decode ends it.
    for _ in 0..PASSES {
        for stage in Stage::ALL {
            if matches!(stage, Stage::SizeAndQp) && !guessed {
                continue;
            }
            if best_fit.1 == 0 && best_fit.0 >= CLEAN_PROBE_FRAMES {
                break;
            }
            let mut all: Vec<_> = if matches!(stage, Stage::SizeAndQp) {
                size_and_qp_search(current, &probe, &grid_probe, &|| ctx.should_stop())
            } else {
                stage.variants(current).into_par_iter().filter_map(probe).collect()
            };
            // Smaller pictures than the real one decode without a complaint, so among equals the
            // largest wins; the stable sort keeps the declared size first among those.
            let prior_qp = current.picture.init_qp_minus26;
            all.sort_by_key(|(fit, settings)| {
                let qp_distance = (settings.picture.init_qp_minus26 - prior_qp).abs();
                std::cmp::Reverse((*fit, settings.size.macroblocks(), std::cmp::Reverse(qp_distance)))
            });
            if let Some((fit, settings)) = all.into_iter().next()
                && fit > best_fit
            {
                (best_fit, current) = (fit, settings);
            }
        }
    }
    (best_fit > baseline).then(|| variant_of(current)).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(error_at: Option<(u32, u32)>, concealed_macroblocks: u32) -> video::FirstPicture {
        video::FirstPicture {
            error_at,
            concealed_macroblocks,
            decoded: true,
        }
    }

    #[test]
    fn the_width_is_the_column_of_a_first_row_error() {
        assert_eq!(columns_of(&picture(Some((50, 0)), 0)), Some(50));
        assert_eq!(columns_of(&picture(Some((0, 1)), 0)), None);
        assert_eq!(columns_of(&picture(Some((3, 2)), 0)), None);
        assert_eq!(columns_of(&picture(None, 0)), None);
    }

    #[test]
    fn the_most_voted_width_wins_and_the_nearest_quantiser_breaks_a_tie() {
        assert_eq!(consensus_columns(&[(23, 50), (24, 7), (25, 7)]), Some((24, 7)));
        assert_eq!(
            consensus_columns(&[(23, 26), (24, 2), (25, 2), (26, 3)]),
            Some((23, 26))
        );
        assert_eq!(consensus_columns(&[(23, 50), (24, 7)]), Some((23, 50)));
        assert_eq!(consensus_columns(&[]), None);
    }

    #[test]
    fn the_height_is_what_the_concealed_macroblocks_leave() {
        let tall = PictureSize {
            width: 800,
            height: 480,
        };
        let size = size_from_concealment(50, tall, &picture(None, 50));
        assert_eq!(
            size,
            Some(PictureSize {
                width: 800,
                height: 464
            })
        );
        assert_eq!(size_from_concealment(50, tall, &picture(None, 51)), None);
    }
}
