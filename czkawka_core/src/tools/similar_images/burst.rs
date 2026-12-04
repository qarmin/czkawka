use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;
use std::{mem, panic};

use crossbeam_channel::Sender;
use fun_time::fun_time;
use image::ImageReader;
use little_exif::exif_tag::ExifTag;
use little_exif::metadata::Metadata;
use log::{debug, error};
use rayon::prelude::*;

use crate::common::consts::HEIC_EXTENSIONS;
use crate::common::model::WorkContinueStatus;
use crate::common::progress_data::{ProgressData, SimilarImagesStage, ToolStage};
use crate::common::progress_stop_handler::{check_if_stop_received, prepare_thread_handler_common};
use crate::common::traits::ResultEntry;
use crate::tools::similar_images::{ImagesEntry, SimilarImages};

const MILLIS_PER_SECOND: i64 = 1000;
const SECONDS_PER_DAY: i64 = 86_400;

impl SimilarImages {
    /// Groups images into bursts - runs of photos whose consecutive capture times differ by at most `max_gap`.
    #[fun_time(message = "find_bursts", level = "debug")]
    pub(crate) fn find_bursts(&mut self, max_gap: Duration, stop_flag: &Arc<AtomicBool>, progress_sender: Option<&Sender<ProgressData>>) -> WorkContinueStatus {
        let images_to_check = mem::take(&mut self.images_to_check);
        if images_to_check.is_empty() {
            return WorkContinueStatus::Continue;
        }

        let progress_handler = prepare_thread_handler_common(progress_sender, ToolStage::SimilarImages(SimilarImagesStage::ReadingCaptureTimes), images_to_check.len(), 0);

        let timed_images: Vec<(i64, ImagesEntry)> = images_to_check
            .into_par_iter()
            .map(|(_path, entry)| {
                if check_if_stop_received(stop_flag) {
                    return None;
                }
                let timed_entry = read_capture_time_and_resolution(entry);
                progress_handler.increase_items(1);
                Some(timed_entry)
            })
            .while_some()
            .collect();

        progress_handler.join_thread();

        if check_if_stop_received(stop_flag) {
            return WorkContinueStatus::Stop;
        }

        let max_gap_ms = i64::try_from(max_gap.as_millis()).unwrap_or(i64::MAX);
        self.similar_vectors = group_into_bursts(timed_images, max_gap_ms);
        debug!("find_bursts - found {} bursts", self.similar_vectors.len());
        self.finalize_groups();

        WorkContinueStatus::Continue
    }
}

fn read_capture_time_and_resolution(mut entry: ImagesEntry) -> (i64, ImagesEntry) {
    let capture_time_ms = read_exif_capture_time_ms(&entry.path).unwrap_or_else(|| modified_date_ms(&entry));
    if let Some((width, height)) = read_resolution(&entry.path) {
        entry.width = width;
        entry.height = height;
    }
    (capture_time_ms, entry)
}

fn modified_date_ms(entry: &ImagesEntry) -> i64 {
    i64::try_from(entry.get_modified_date()).unwrap_or(i64::MAX).saturating_mul(MILLIS_PER_SECOND)
}

// Only the header is parsed, so this stays cheap; formats unknown to the `image` crate keep 0x0.
fn read_resolution(path: &Path) -> Option<(u32, u32)> {
    ImageReader::open(path).ok()?.with_guessed_format().ok()?.into_dimensions().ok()
}

fn read_exif_capture_time_ms(path: &Path) -> Option<i64> {
    // little_exif can panic on malformed files, and its HEIF reader is not reliable enough yet
    if path.extension().is_some_and(|ext| HEIC_EXTENSIONS.contains(&ext.to_string_lossy().to_lowercase().as_str())) {
        return None;
    }
    let metadata = panic::catch_unwind(|| Metadata::new_from_path(path)).unwrap_or_else(|_| {
        error!("little-exif panicked while reading capture time of \"{}\"", path.to_string_lossy());
        Err(std::io::Error::other("Panic in little-exif"))
    });
    let metadata = metadata.ok()?;

    let date_time = match metadata.get_tag(&ExifTag::DateTimeOriginal(String::new())).next() {
        Some(ExifTag::DateTimeOriginal(value)) => value.clone(),
        _ => return None,
    };
    let sub_seconds = match metadata.get_tag(&ExifTag::SubSecTimeOriginal(String::new())).next() {
        Some(ExifTag::SubSecTimeOriginal(value)) => Some(value.clone()),
        _ => None,
    };
    let offset = match metadata.get_tag(&ExifTag::OffsetTimeOriginal(String::new())).next() {
        Some(ExifTag::OffsetTimeOriginal(value)) => Some(value.clone()),
        _ => None,
    };

    parse_exif_capture_time_ms(&date_time, sub_seconds.as_deref(), offset.as_deref())
}

/// Converts EXIF `DateTimeOriginal` (`YYYY:MM:DD HH:MM:SS`) with optional `SubSecTimeOriginal` and
/// `OffsetTimeOriginal` (`+HH:MM`) into milliseconds since the Unix epoch.
///
/// Without an offset the local time is treated as UTC, which is fine because only differences
/// between photos from the same camera matter.
pub(crate) fn parse_exif_capture_time_ms(date_time: &str, sub_seconds: Option<&str>, offset: Option<&str>) -> Option<i64> {
    let date_time = date_time.trim_matches(|c: char| c == '\0' || c.is_whitespace());
    let (date, time) = date_time.split_once(' ')?;
    let [year, month, day] = parse_numbers::<3>(date, ':')?;
    let [hour, minute, second] = parse_numbers::<3>(time, ':')?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 || second > 60 {
        return None;
    }

    let seconds = days_from_civil(year, month, day) * SECONDS_PER_DAY + hour * 3600 + minute * 60 + second - offset.and_then(parse_offset_seconds).unwrap_or(0);
    Some(seconds * MILLIS_PER_SECOND + sub_seconds.map_or(0, parse_sub_seconds_ms))
}

fn parse_numbers<const N: usize>(text: &str, separator: char) -> Option<[i64; N]> {
    let mut numbers = [0; N];
    let mut parts = text.trim().split(separator);
    for number in &mut numbers {
        *number = parts.next()?.trim().parse().ok()?;
    }
    parts.next().is_none().then_some(numbers)
}

// "5" means 500 ms and "123456" means 123 ms - the value is a decimal fraction of a second
fn parse_sub_seconds_ms(sub_seconds: &str) -> i64 {
    let digits: String = sub_seconds.trim_matches(|c: char| c == '\0' || c.is_whitespace()).chars().take(3).collect();
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return 0;
    }
    format!("{digits:0<3}").parse().unwrap_or(0)
}

fn parse_offset_seconds(offset: &str) -> Option<i64> {
    let offset = offset.trim_matches(|c: char| c == '\0' || c.is_whitespace());
    let (sign, rest) = if let Some(rest) = offset.strip_prefix('+') {
        (1, rest)
    } else {
        (-1, offset.strip_prefix('-')?)
    };
    let [hours, minutes] = parse_numbers::<2>(rest, ':')?;
    Some(sign * (hours * 3600 + minutes * 60))
}

// Howard Hinnant's algorithm - days since 1970-01-01 in the proleptic Gregorian calendar
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let day_of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// Splits images into runs where each photo was taken at most `max_gap_ms` after the previous one.
///
/// Single images are dropped. `difference` of every entry is set to its offset in milliseconds
/// from the first photo of its burst, so sorting by it gives the shooting order.
pub(crate) fn group_into_bursts(mut timed_images: Vec<(i64, ImagesEntry)>, max_gap_ms: i64) -> Vec<Vec<ImagesEntry>> {
    timed_images.sort_unstable_by(|(time_a, entry_a), (time_b, entry_b)| time_a.cmp(time_b).then_with(|| entry_a.path.cmp(&entry_b.path)));

    let mut bursts = Vec::new();
    let mut current_burst: Vec<ImagesEntry> = Vec::new();
    let mut burst_start = 0;
    let mut previous_time = None;

    for (time, mut entry) in timed_images {
        if previous_time.is_some_and(|previous| time - previous > max_gap_ms) {
            push_if_burst(&mut bursts, mem::take(&mut current_burst));
        }
        if current_burst.is_empty() {
            burst_start = time;
        }
        entry.difference = u32::try_from(time - burst_start).unwrap_or(u32::MAX);
        current_burst.push(entry);
        previous_time = Some(time);
    }
    push_if_burst(&mut bursts, current_burst);

    bursts
}

fn push_if_burst(bursts: &mut Vec<Vec<ImagesEntry>>, burst: Vec<ImagesEntry>) {
    if burst.len() > 1 {
        bursts.push(burst);
    }
}

/// Formats a burst offset (stored in [`ImagesEntry::difference`]) as e.g. `+1.250 s`.
pub fn get_string_from_burst_offset(offset_ms: u32) -> String {
    format!("+{}.{:03} s", offset_ms / 1000, offset_ms % 1000)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn entry(name: &str) -> ImagesEntry {
        ImagesEntry {
            path: PathBuf::from(name),
            size: 100,
            width: 0,
            height: 0,
            modified_date: 0,
            hashes: Vec::new(),
            difference: 0,
        }
    }

    fn names(bursts: &[Vec<ImagesEntry>]) -> Vec<Vec<String>> {
        bursts.iter().map(|burst| burst.iter().map(|e| e.path.to_string_lossy().to_string()).collect()).collect()
    }

    #[test]
    fn test_parse_exif_capture_time() {
        assert_eq!(parse_exif_capture_time_ms("1970:01:01 00:00:00", None, None), Some(0));
        assert_eq!(parse_exif_capture_time_ms("2024:03:15 12:30:45", None, None), Some(1_710_505_845_000));
        assert_eq!(parse_exif_capture_time_ms("2024:03:15 12:30:45\0", Some("123"), None), Some(1_710_505_845_123));
        assert_eq!(parse_exif_capture_time_ms("2024:03:15 12:30:45", Some("5"), None), Some(1_710_505_845_500));
        assert_eq!(parse_exif_capture_time_ms("2024:03:15 12:30:45", Some("123456"), None), Some(1_710_505_845_123));
        assert_eq!(parse_exif_capture_time_ms("2024:03:15 14:30:45", None, Some("+02:00")), Some(1_710_505_845_000));
        assert_eq!(parse_exif_capture_time_ms("2024:03:15 07:30:45", None, Some("-05:00")), Some(1_710_505_845_000));
    }

    #[test]
    fn test_parse_exif_capture_time_invalid() {
        assert_eq!(parse_exif_capture_time_ms("", None, None), None);
        assert_eq!(parse_exif_capture_time_ms("0000:00:00 00:00:00", None, None), None);
        assert_eq!(parse_exif_capture_time_ms("2024:13:01 00:00:00", None, None), None);
        assert_eq!(parse_exif_capture_time_ms("2024-03-15 12:30:45", None, None), None);
        assert_eq!(parse_exif_capture_time_ms("    :  :     :  :  ", None, None), None);
        assert_eq!(parse_exif_capture_time_ms("2024:03:15 12:30:45", Some("ab"), Some("bad")), Some(1_710_505_845_000));
    }

    #[test]
    fn test_group_into_bursts_splits_on_gap() {
        let images = vec![
            (10_000, entry("c")),
            (0, entry("a")),
            (400, entry("b")),
            (10_900, entry("d")),
            (11_800, entry("e")),
            (50_000, entry("single")),
        ];
        let bursts = group_into_bursts(images, 1000);
        assert_eq!(names(&bursts), vec![vec!["a", "b"], vec!["c", "d", "e"]]);
        let offsets: Vec<Vec<u32>> = bursts.iter().map(|burst| burst.iter().map(|e| e.difference).collect()).collect();
        assert_eq!(offsets, vec![vec![0, 400], vec![0, 900, 1800]]);
    }

    #[test]
    fn test_group_into_bursts_gap_is_inclusive_and_chained() {
        let images = (0..10).map(|i| (i * 300, entry(&format!("img_{i}")))).collect();
        let bursts = group_into_bursts(images, 300);
        assert_eq!(bursts.len(), 1);
        assert_eq!(bursts[0].len(), 10);
    }

    #[test]
    fn test_group_into_bursts_without_bursts() {
        assert!(group_into_bursts(Vec::new(), 1000).is_empty());
        let images = vec![(0, entry("a")), (5000, entry("b"))];
        assert!(group_into_bursts(images, 1000).is_empty());
    }

    #[test]
    fn test_read_exif_capture_time_from_jpeg() {
        let temp_dir = tempfile::TempDir::new().unwrap();
        let path = temp_dir.path().join("photo.jpg");
        image::DynamicImage::new_rgb8(16, 8).save(&path).unwrap();
        assert_eq!(read_exif_capture_time_ms(&path), None);

        let mut metadata = Metadata::new();
        metadata.set_tag(ExifTag::DateTimeOriginal("2024:03:15 14:30:45".to_string()));
        metadata.set_tag(ExifTag::SubSecTimeOriginal("250".to_string()));
        metadata.set_tag(ExifTag::OffsetTimeOriginal("+02:00".to_string()));
        metadata.write_to_file(&path).unwrap();

        assert_eq!(read_exif_capture_time_ms(&path), Some(1_710_505_845_250));
        assert_eq!(read_resolution(&path), Some((16, 8)));
    }

    #[test]
    fn test_burst_offset_string() {
        assert_eq!(get_string_from_burst_offset(0), "+0.000 s");
        assert_eq!(get_string_from_burst_offset(1250), "+1.250 s");
    }
}
