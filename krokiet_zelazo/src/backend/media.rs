//! The tools that read the content of media files: similar videos, similar music and EXIF tags.

use czkawka_core::{
    common::{model::CheckingMethod, split_path_compare, traits::ResultEntry},
    tools::{
        exif_remover::{ExifEntry, ExifRemover, ExifRemoverParameters},
        same_music::{MusicEntry, MusicSimilarity, SameMusic, SameMusicParameters, core::format_audio_duration},
        similar_videos::{
            DEFAULT_AUDIO_LENGTH_RATIO, DEFAULT_AUDIO_MAXIMUM_DIFFERENCE, DEFAULT_AUDIO_MIN_DURATION_SECONDS,
            DEFAULT_AUDIO_SIMILARITY_PERCENT, DEFAULT_DURATION_TOLERANCE_PCT, DEFAULT_MIN_MATCHING_WINDOWS,
            DEFAULT_SKIP_FORWARD_AMOUNT, DEFAULT_SUBCLIP_MIN_MATCH, DEFAULT_VID_HASH_DURATION, DEFAULT_WINDOW_COUNT,
            SimilarVideos, SimilarVideosParameters, VideosEntry,
            core::{format_bitrate_opt, format_duration_opt},
        },
        video_optimizer::{
            VideoCropEntry, VideoCropParams, VideoCroppingMechanism, VideoOptimizer, VideoOptimizerParameters,
            VideoTranscodeEntry, VideoTranscodeParams,
        },
    },
};

use super::{
    Context, ScanOutput, cells,
    groups::{finish, grouped},
    simple::finish as finish_flat,
};
use crate::{
    data::{Column, Crop, Hidden, Row, Tool},
    options::{Combo, SubCheck, Switch, TextField, ToolOption},
};

/// Krokiet's default tolerance of the visual comparison of videos.
const VIDEO_TOLERANCE: i32 = 15;
const VIDEO_THUMBNAIL_PERCENTAGE: u8 = 10;
const VIDEO_THUMBNAIL_TILES: u8 = 2;
const MUSIC_MAXIMUM_DIFFERENCE: f64 = 3.0;
const MUSIC_MINIMAL_FRAGMENT: f32 = 5.0;

fn with_thumbnail(mut row: Row, thumbnail: Option<&std::path::Path>) -> Row {
    if let Some(path) = thumbnail {
        row.set_hidden(Hidden::Thumbnail(path.to_string_lossy().into_owned()));
    }
    row
}

fn video_row(entry: &VideosEntry) -> Row {
    let (directory, file) = cells::split(entry.get_path());
    let dimensions = match (entry.width, entry.height) {
        (Some(width), Some(height)) => format!("{width}x{height}"),
        _ => String::new(),
    };
    let row = cells::row(
        Tool::SimilarVideos,
        &[
            (Column::Size, cells::size(entry.size)),
            (Column::FileName, file),
            (Column::Path, directory),
            (Column::Dimensions, dimensions),
            (Column::Duration, format_duration_opt(entry.duration)),
            (Column::Bitrate, format_bitrate_opt(entry.bitrate)),
            (
                Column::Fps,
                entry.fps.map_or_else(String::new, |fps| format!("{fps:.2}")),
            ),
            (Column::Codec, entry.codec.clone().unwrap_or_default()),
            (Column::ModificationDate, cells::date(entry.get_modified_date())),
        ],
    );
    with_thumbnail(row.with_bytes(entry.size), entry.thumbnail_path.as_deref())
}

pub fn similar_videos(context: &Context<'_>) -> ScanOutput {
    let request = context.request;
    let on = |check| request.on(Switch::Sub(Tool::SimilarVideos, check));
    let number = &request.settings;
    let params = SimilarVideosParameters::new(
        number.number(TextField::VideoMaxDifference).unwrap_or(VIDEO_TOLERANCE),
        on(SubCheck::IgnoreSameVideoSize),
        on(SubCheck::IgnoreSameVideoResolution),
        number
            .number(TextField::VideoSkip)
            .unwrap_or(DEFAULT_SKIP_FORWARD_AMOUNT),
        number
            .number(TextField::VideoHashDuration)
            .unwrap_or(DEFAULT_VID_HASH_DURATION),
        on(SubCheck::CropDetect),
        number
            .number(TextField::VideoWindowCount)
            .unwrap_or(DEFAULT_WINDOW_COUNT),
        number
            .number(TextField::VideoDurationTolerance)
            .unwrap_or(DEFAULT_DURATION_TOLERANCE_PCT),
        number
            .number(TextField::VideoMinMatchingWindows)
            .unwrap_or(DEFAULT_MIN_MATCHING_WINDOWS),
        number
            .number(TextField::VideoSubclipMinMatch)
            .unwrap_or(DEFAULT_SUBCLIP_MIN_MATCH),
        request.on(Switch::Tools(ToolOption::GenerateThumbnails)),
        number
            .number(TextField::ThumbnailPosition)
            .unwrap_or(VIDEO_THUMBNAIL_PERCENTAGE),
        request.on(Switch::Tools(ToolOption::GenerateGrid)),
        number
            .number(TextField::ThumbnailTiles)
            .unwrap_or(VIDEO_THUMBNAIL_TILES),
        on(SubCheck::VideoAudio),
        number
            .number(TextField::AudioSimilarityPercent)
            .unwrap_or(DEFAULT_AUDIO_SIMILARITY_PERCENT),
        number
            .number(TextField::AudioMaxDifference)
            .unwrap_or(DEFAULT_AUDIO_MAXIMUM_DIFFERENCE),
        number
            .number(TextField::AudioLengthRatio)
            .unwrap_or(DEFAULT_AUDIO_LENGTH_RATIO),
        number
            .number(TextField::AudioMinDuration)
            .unwrap_or(DEFAULT_AUDIO_MIN_DURATION_SECONDS),
    );
    let mut tool = SimilarVideos::new(params);
    request.configure(&mut tool);
    context.search(&mut tool);
    let by_size_then_path = |a: &VideosEntry, b: &VideosEntry| {
        b.size
            .cmp(&a.size)
            .then_with(|| split_path_compare(a.get_path(), b.get_path()))
    };
    if tool.get_use_reference() {
        let mut originals = tool.get_similar_videos_referenced().clone();
        for (_, group) in &mut originals {
            group.sort_unstable_by(by_size_then_path);
        }
        originals.sort_by_key(|(_, group)| std::cmp::Reverse(group.iter().map(|entry| entry.size).sum::<u64>()));
        let rows = originals
            .iter()
            .flat_map(|(original, group)| {
                std::iter::once(video_row(original).into_header()).chain(group.iter().map(video_row))
            })
            .collect();
        return finish(context, tool, rows, None, |files, groups| {
            (files, format!("Found {files} similar videos in {groups} groups"))
        });
    }
    let mut groups: Vec<Vec<VideosEntry>> = tool.get_similar_videos().clone();
    for group in &mut groups {
        group.sort_unstable_by(by_size_then_path);
    }
    groups.sort_by_key(|group| std::cmp::Reverse(group.iter().map(|entry| entry.size).sum::<u64>()));
    let rows = grouped(
        groups
            .iter()
            .map(|group| group.iter().map(video_row).collect())
            .collect(),
    );
    finish(context, tool, rows, None, |files, groups| {
        let found = files.saturating_sub(groups);
        (found, format!("Found {found} similar videos in {groups} groups"))
    })
}

fn music_row(entry: &MusicEntry) -> Row {
    let (directory, file) = cells::split(entry.get_path());
    cells::row(
        Tool::MusicDuplicates,
        &[
            (Column::Size, cells::size(entry.size)),
            (Column::FileName, file),
            (Column::Title, entry.track_title.clone()),
            (Column::Artist, entry.track_artist.clone()),
            (Column::Year, entry.year.clone()),
            (Column::Bitrate, entry.bitrate.to_string()),
            (Column::Length, format_audio_duration(entry.length)),
            (Column::Genre, entry.genre.clone()),
            (Column::Path, directory),
            (Column::ModificationDate, cells::date(entry.get_modified_date())),
        ],
    )
    .with_bytes(entry.size)
}

pub fn music(context: &Context<'_>) -> ScanOutput {
    let request = context.request;
    let on = |check| request.on(Switch::Sub(Tool::MusicDuplicates, check));
    let mut similarity = MusicSimilarity::NONE;
    for (check, flag) in [
        (SubCheck::Title, MusicSimilarity::TRACK_TITLE),
        (SubCheck::Artist, MusicSimilarity::TRACK_ARTIST),
        (SubCheck::Bitrate, MusicSimilarity::BITRATE),
        (SubCheck::Length, MusicSimilarity::LENGTH),
        (SubCheck::Year, MusicSimilarity::YEAR),
        (SubCheck::Genre, MusicSimilarity::GENRE),
    ] {
        if on(check) {
            similarity |= flag;
        }
    }
    let method = request
        .settings
        .pick(
            Combo::MusicCheckType,
            [CheckingMethod::AudioTags, CheckingMethod::AudioContent],
        )
        .unwrap_or(CheckingMethod::AudioTags);
    if method == CheckingMethod::AudioTags && similarity == MusicSimilarity::NONE {
        return ScanOutput::failed(krokiet_zelazo_widgets::i18n::fl(
            "rust_no_music_tags_selected",
            &[],
            "Select at least one tag to compare, or switch the check type to audio content.".to_owned(),
        ));
    }
    let params = SameMusicParameters::new(
        similarity,
        on(SubCheck::ApproximateTags),
        method,
        request
            .settings
            .number(TextField::MusicMinFragment)
            .unwrap_or(MUSIC_MINIMAL_FRAGMENT),
        request
            .settings
            .number(TextField::MusicMaxDifference)
            .unwrap_or(MUSIC_MAXIMUM_DIFFERENCE),
        on(SubCheck::SimilarTitles),
    );
    let mut tool = SameMusic::new(params);
    request.configure(&mut tool);
    context.search(&mut tool);
    let by_size = |entries: &mut Vec<MusicEntry>| entries.sort_unstable_by_key(|entry| std::cmp::Reverse(entry.size));
    if tool.get_use_reference() {
        let mut originals = tool.get_similar_music_referenced().clone();
        originals.sort_by_cached_key(|(_, group)| std::cmp::Reverse(group.iter().map(|entry| entry.size).sum::<u64>()));
        let rows = originals
            .iter_mut()
            .flat_map(|(original, group)| {
                by_size(group);
                std::iter::once(music_row(original).into_header()).chain(group.iter().map(music_row))
            })
            .collect();
        return finish(context, tool, rows, None, |files, groups| {
            (files, format!("Found {files} similar music files in {groups} groups"))
        });
    }
    let mut groups: Vec<Vec<MusicEntry>> = tool.get_duplicated_music_entries().clone();
    groups.sort_by_cached_key(|group| std::cmp::Reverse(group.iter().map(|entry| entry.size).sum::<u64>()));
    for group in &mut groups {
        by_size(group);
    }
    let rows = grouped(
        groups
            .iter()
            .map(|group| group.iter().map(music_row).collect())
            .collect(),
    );
    finish(context, tool, rows, None, |files, groups| {
        let found = files.saturating_sub(groups);
        (found, format!("Found {found} similar music files in {groups} groups"))
    })
}

fn exif_row(entry: &ExifEntry) -> Row {
    let (directory, file) = cells::split(entry.get_path());
    let names: Vec<&str> = entry.exif_tags.iter().map(|tag| tag.name.as_str()).collect();
    let mut row = cells::row(
        Tool::ExifRemover,
        &[
            (Column::Size, cells::size(entry.size)),
            (Column::FileName, file),
            (Column::Path, directory),
            (Column::ExifTags, format!("{} ({})", names.len(), names.join(", "))),
            (Column::ModificationDate, cells::date(entry.get_modified_date())),
        ],
    );
    row.set_hidden(Hidden::ExifTags(
        entry
            .exif_tags
            .iter()
            .map(|tag| (tag.code, tag.group.clone()))
            .collect(),
    ));
    row.with_bytes(entry.size)
}

pub fn exif(context: &Context<'_>) -> ScanOutput {
    let mut tool = ExifRemover::new(ExifRemoverParameters::new(
        context
            .request
            .settings
            .text(TextField::ExifIgnoredTags)
            .split(',')
            .map(|tag| tag.trim().to_owned())
            .filter(|tag| !tag.is_empty())
            .collect(),
    ));
    context.request.configure(&mut tool);
    context.search(&mut tool);
    let mut entries = tool.get_exif_files().clone();
    entries.sort_unstable_by_key(|entry| std::cmp::Reverse(entry.exif_tags.len()));
    let rows: Vec<Row> = entries.iter().map(exif_row).collect();
    finish_flat(context, tool, rows, "files with EXIF tags", None)
}

fn optimizer_row(
    path: &std::path::Path,
    size: u64,
    modified: u64,
    codec: &str,
    size_of_picture: (u32, u32),
    new_dimensions: String,
    duration: f64,
    bitrate: Option<u64>,
) -> Row {
    let (directory, file) = cells::split(path);
    cells::row(
        Tool::VideoOptimizer,
        &[
            (Column::Size, cells::size(size)),
            (Column::FileName, file),
            (Column::Path, directory),
            (Column::Codec, codec.to_owned()),
            (
                Column::Dimensions,
                format!("{}x{}", size_of_picture.0, size_of_picture.1),
            ),
            (Column::NewDimensions, new_dimensions),
            (Column::Duration, format_duration_opt(Some(duration))),
            (Column::Bitrate, format_bitrate_opt(bitrate)),
            (Column::ModificationDate, cells::date(modified)),
        ],
    )
    .with_bytes(size)
}

fn transcode_row(entry: &VideoTranscodeEntry) -> Row {
    let row = optimizer_row(
        &entry.path,
        entry.size,
        entry.modified_date,
        &entry.codec,
        (entry.width, entry.height),
        "-".to_owned(),
        entry.duration,
        entry.bitrate,
    );
    with_thumbnail(row, entry.thumbnail_path.as_deref())
}

fn crop_row(entry: &VideoCropEntry, static_content: bool) -> Option<Row> {
    let (left, top, right, bottom) = entry.new_image_dimensions;
    if left > right || top > bottom {
        return None;
    }
    let (width, height) = (right - left, bottom - top);
    let cut = format!(
        "{width}x{height} ({}x{})",
        i64::from(entry.width) - i64::from(width),
        i64::from(entry.height) - i64::from(height)
    );
    let mut row = optimizer_row(
        &entry.path,
        entry.size,
        entry.modified_date,
        &entry.codec,
        (entry.width, entry.height),
        cut,
        entry.duration,
        entry.bitrate,
    );
    row = with_thumbnail(row, entry.thumbnail_path.as_deref());
    row.set_crop(Crop {
        rectangle: entry.new_image_dimensions,
        static_content,
    });
    Some(row)
}

pub fn video_optimizer(context: &Context<'_>) -> ScanOutput {
    let request = context.request;
    let settings = &request.settings;
    let thumbnails = (
        request.on(Switch::Tools(ToolOption::GenerateThumbnails)),
        settings
            .number(TextField::ThumbnailPosition)
            .unwrap_or(VIDEO_THUMBNAIL_PERCENTAGE),
        request.on(Switch::Tools(ToolOption::GenerateGrid)),
        settings
            .number(TextField::ThumbnailTiles)
            .unwrap_or(VIDEO_THUMBNAIL_TILES),
    );
    let crop = settings.pick(Combo::OptimizerMode, [true, false]).unwrap_or(false);
    let static_content = settings.pick(Combo::CropType, [false, true]).unwrap_or(false);
    let params = if crop {
        let mechanism = settings
            .pick(
                Combo::CropType,
                [VideoCroppingMechanism::BlackBars, VideoCroppingMechanism::StaticContent],
            )
            .unwrap_or(VideoCroppingMechanism::BlackBars);
        VideoOptimizerParameters::VideoCrop(VideoCropParams::with_custom_params(
            mechanism,
            settings.number(TextField::BlackThreshold).unwrap_or(20),
            settings.number(TextField::BlackBarPercentage).unwrap_or(90),
            settings.number(TextField::MaxSamples).unwrap_or(60),
            settings.number(TextField::MinCropSize).unwrap_or(20),
            thumbnails.0,
            thumbnails.1,
            thumbnails.2,
            thumbnails.3,
        ))
    } else {
        VideoOptimizerParameters::VideoTranscode(VideoTranscodeParams::new(
            request
                .list(TextField::ExcludedCodecs)
                .into_iter()
                .map(|codec| codec.to_lowercase())
                .collect(),
            thumbnails.0,
            thumbnails.1,
            thumbnails.2,
            thumbnails.3,
        ))
    };
    let mut tool = VideoOptimizer::new(params);
    request.configure(&mut tool);
    context.search(&mut tool);
    let rows: Vec<Row> = if crop {
        tool.get_video_crop_entries()
            .iter()
            .filter_map(|entry| crop_row(entry, static_content))
            .collect()
    } else {
        tool.get_video_transcode_entries().iter().map(transcode_row).collect()
    };
    finish_flat(context, tool, rows, "videos to optimize", None)
}
