//! The scans of audio and video: similar videos (compared by their pictures or their sound) and the same music.

use std::sync::{Arc, atomic::AtomicBool};

use czkawka_core::{
    common::{model::CheckingMethod, progress_data::ProgressData, tool_data::CommonData, traits::Search},
    tools::{
        exif_remover::{ExifRemover, ExifRemoverParameters},
        same_music::{MusicEntry, MusicSimilarity, SameMusic, SameMusicParameters},
        similar_videos::{
            DEFAULT_CROP_DETECT, DEFAULT_DURATION_TOLERANCE_PCT, DEFAULT_MIN_MATCHING_WINDOWS,
            DEFAULT_SKIP_FORWARD_AMOUNT, DEFAULT_SUBCLIP_MIN_MATCH, DEFAULT_VID_HASH_DURATION,
            DEFAULT_VIDEO_PERCENTAGE_FOR_THUMBNAIL, DEFAULT_WINDOW_COUNT, SimilarVideos, SimilarVideosParameters,
            VideosEntry,
        },
    },
};

use crate::{
    backend::{Group, ScanRequest, Scanned, grouped_rows, split},
    data::Row,
    i18n::{ids, tr_with},
    options::{Choice, MUSIC_AUDIO_CONTENT, VIDEO_METHOD_AUDIO, VIDEO_TOLERANCES},
};

const SECONDS_PER_MINUTE: u64 = 60;
const MUSIC_METHODS: [CheckingMethod; 2] = [CheckingMethod::AudioTags, CheckingMethod::AudioContent];
const _: () = assert!(matches!(
    MUSIC_METHODS[MUSIC_AUDIO_CONTENT],
    CheckingMethod::AudioContent
));
const NO_TAGS_MARK: &str = "?";
const THUMBNAIL_GRID_TILES: u8 = 2;

/// Presets of the audio match of videos, the same numbers as Krokiet uses.
struct AudioPreset {
    similarity_percent: f64,
    maximum_difference: f64,
    length_ratio: f64,
    min_duration_seconds: u32,
}

const AUDIO_PRESETS: [AudioPreset; 3] = [
    AudioPreset {
        similarity_percent: 90.0,
        maximum_difference: 2.0,
        length_ratio: 0.85,
        min_duration_seconds: 5,
    },
    AudioPreset {
        similarity_percent: 90.0,
        maximum_difference: 4.0,
        length_ratio: 0.05,
        min_duration_seconds: 10,
    },
    AudioPreset {
        similarity_percent: 25.0,
        maximum_difference: 6.0,
        length_ratio: 0.4,
        min_duration_seconds: 10,
    },
];

fn duration_text(seconds: Option<f64>) -> String {
    let Some(seconds) = seconds else {
        return String::new();
    };
    let seconds = seconds.max(0.0);
    if seconds < SECONDS_PER_MINUTE as f64 {
        return format!("{seconds:.0} s");
    }
    let whole = seconds as u64;
    format!("{}:{:02}", whole / SECONDS_PER_MINUTE, whole % SECONDS_PER_MINUTE)
}

pub fn similar_videos(
    request: &ScanRequest,
    stop: &Arc<AtomicBool>,
    progress: &crossbeam_channel::Sender<ProgressData>,
) -> Scanned {
    let preset = AUDIO_PRESETS
        .get(request.choices.get(Choice::AudioPreset))
        .unwrap_or(&AUDIO_PRESETS[1]);
    let compare_audio = request.choices.get(Choice::VideoMethod) == VIDEO_METHOD_AUDIO;
    let tolerance = VIDEO_TOLERANCES
        .get(request.choices.get(Choice::VideoSimilarity))
        .copied()
        .unwrap_or(VIDEO_TOLERANCES[1]);
    let params = SimilarVideosParameters::new(
        tolerance,
        false,
        false,
        DEFAULT_SKIP_FORWARD_AMOUNT,
        DEFAULT_VID_HASH_DURATION,
        DEFAULT_CROP_DETECT,
        DEFAULT_WINDOW_COUNT,
        DEFAULT_DURATION_TOLERANCE_PCT,
        DEFAULT_MIN_MATCHING_WINDOWS,
        DEFAULT_SUBCLIP_MIN_MATCH,
        false,
        DEFAULT_VIDEO_PERCENTAGE_FOR_THUMBNAIL,
        false,
        THUMBNAIL_GRID_TILES,
        compare_audio,
        preset.similarity_percent,
        preset.maximum_difference,
        preset.length_ratio,
        preset.min_duration_seconds,
    );
    let mut tool = SimilarVideos::new(params);
    request.configure(&mut tool);
    tool.search(stop, Some(progress));
    let groups: Vec<Group<VideosEntry>> = if tool.get_use_reference() {
        Group::all_referenced(tool.get_similar_videos_referenced())
    } else {
        tool.get_similar_videos().iter().map(Group::plain).collect()
    };
    let rows = grouped_rows(
        groups,
        |entry| entry.size,
        |group| tr_with(ids::SIMILAR_VIDEOS_GROUP_HEADER, &[("count", group.len().into())]),
        |entry| {
            let (directory, name) = split(&entry.path);
            let length = duration_text(entry.duration);
            Row::file(entry.path.to_string_lossy().into_owned(), name, directory)
                .with_extra(length)
                .with_size(entry.size)
        },
    );
    (rows, tool.get_stopped_search())
}

fn tag(text: &str) -> &str {
    if text.is_empty() { NO_TAGS_MARK } else { text }
}

fn music_fields(chosen: MusicSimilarity) -> MusicSimilarity {
    if chosen.is_empty() {
        MusicSimilarity::TRACK_TITLE | MusicSimilarity::TRACK_ARTIST
    } else {
        chosen
    }
}

pub fn same_music(
    request: &ScanRequest,
    stop: &Arc<AtomicBool>,
    progress: &crossbeam_channel::Sender<ProgressData>,
) -> Scanned {
    let method = MUSIC_METHODS
        .get(request.choices.get(Choice::MusicMethod))
        .copied()
        .unwrap_or(CheckingMethod::AudioTags);
    let params = SameMusicParameters::new(
        music_fields(request.music_fields),
        request.music_approximate,
        method,
        0.0,
        0.0,
        false,
    );
    let mut tool = SameMusic::new(params);
    request.configure(&mut tool);
    tool.search(stop, Some(progress));
    let groups: Vec<Group<MusicEntry>> = if tool.get_use_reference() {
        Group::all_referenced(tool.get_similar_music_referenced())
    } else {
        tool.get_duplicated_music_entries().iter().map(Group::plain).collect()
    };
    let rows = grouped_rows(
        groups,
        |entry| entry.size,
        |group| tr_with(ids::SAME_MUSIC_GROUP_HEADER, &[("count", group.len().into())]),
        |entry| {
            let (directory, name) = split(&entry.path);
            let extra = format!("{} - {}", tag(&entry.track_artist), tag(&entry.track_title));
            Row::file(entry.path.to_string_lossy().into_owned(), name, directory)
                .with_extra(extra)
                .with_size(entry.size)
        },
    );
    (rows, tool.get_stopped_search())
}

pub fn exif_remover(
    request: &ScanRequest,
    stop: &Arc<AtomicBool>,
    progress: &crossbeam_channel::Sender<ProgressData>,
) -> Scanned {
    let mut tool = ExifRemover::new(ExifRemoverParameters::new(Vec::new()));
    request.configure(&mut tool);
    tool.search(stop, Some(progress));
    let mut entries: Vec<_> = tool.get_exif_files().iter().collect();
    entries.sort_unstable_by_key(|entry| std::cmp::Reverse(entry.size));
    let rows = entries
        .into_iter()
        .map(|entry| {
            let (directory, name) = split(&entry.path);
            Row::file(entry.path.to_string_lossy().into_owned(), name, directory)
                .with_extra(format!("{} tags", entry.exif_tags.len()))
                .with_size(entry.size)
        })
        .collect();
    (rows, tool.get_stopped_search())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_duration_below_a_minute_is_in_seconds() {
        assert_eq!(duration_text(Some(42.4)), "42 s");
        assert_eq!(duration_text(Some(61.0)), "1:01");
        assert_eq!(duration_text(None), "");
    }

    #[test]
    fn no_chosen_tag_falls_back_to_title_and_artist() {
        let fallback = MusicSimilarity::TRACK_TITLE | MusicSimilarity::TRACK_ARTIST;
        assert_eq!(music_fields(MusicSimilarity::NONE), fallback);
        assert_eq!(music_fields(MusicSimilarity::YEAR), MusicSimilarity::YEAR);
    }
}
