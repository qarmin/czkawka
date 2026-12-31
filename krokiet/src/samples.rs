//! The small made-up results of each tool: what the screenshots of the original show, by tool.

use crate::data::{Column, DATE, HOME, Row, Tool};

fn path(rest: &str) -> String {
    format!("{HOME}/{rest}")
}

/// A scan's results for `tool`, as Krokiet lists them.
pub fn results(tool: Tool) -> Vec<Row> {
    let groups = |groups: &[&[[&str; 3]]]| -> Vec<Row> {
        let mut rows = Vec::new();
        for group in groups {
            rows.push(Row::header());
            for [size, name, folder] in *group {
                rows.push(Row::of(&[size, name, &path(folder), DATE]));
            }
        }
        rows
    };
    match tool {
        Tool::DuplicateFiles => groups(&[
            &[
                ["117.19 KiB", "report.pdf", "Documents"],
                ["117.19 KiB", "report_final.pdf", "Documents/old"],
                ["117.19 KiB", "report.pdf", "Projects"],
            ],
            &[
                ["117.19 KiB", "holiday.jpg", "Documents/old"],
                ["117.19 KiB", "IMG_0001.jpg", "Photos/2023"],
                ["117.19 KiB", "IMG_0001.jpg", "Photos/Backup"],
            ],
            &[
                ["117.19 KiB", "song.mp3", "Music"],
                ["117.19 KiB", "song_copy.mp3", "Music"],
            ],
        ]),
        Tool::BigFiles => [
            ["4.77 MiB", "big_build.bin", "Projects/zelazo/target"],
            ["117.19 KiB", "report.pdf", "Documents"],
            ["117.19 KiB", "report.pdf", "Projects"],
            ["117.19 KiB", "song.mp3", "Music"],
            ["117.19 KiB", "song_copy.mp3", "Music"],
            ["117.19 KiB", "holiday.jpg", "Documents/old"],
            ["117.19 KiB", "report_final.pdf", "Documents/old"],
            ["117.19 KiB", "IMG_0001.jpg", "Photos/2023"],
            ["117.19 KiB", "IMG_0001.jpg", "Photos/Backup"],
        ]
        .iter()
        .map(|[size, name, folder]| Row::of(&[size, name, &path(folder), DATE]))
        .collect(),
        Tool::EmptyFolders => [["Nested", "Empty"], ["Empty", ""]]
            .iter()
            .map(|[name, folder]| Row::of(&[name, path(folder).trim_end_matches('/'), DATE]))
            .collect(),
        Tool::EmptyFiles => [
            ["empty.txt", "Documents"],
            ["empty.log", "Music"],
            ["notes.tmp", "Projects"],
        ]
        .iter()
        .map(|[name, folder]| Row::of(&["0 B", name, &path(folder), DATE]))
        .collect(),
        Tool::TemporaryFiles => vec![Row::of(&["0 B", "notes.tmp", &path("Projects"), DATE])],
        Tool::SimilarImages => {
            let groups: [&[(&str, &str, &str, &str)]; 3] = [
                &[
                    ("Original", "1920x1080", "IMG_0001.jpg", "Photos/2023"),
                    ("Very High", "1280x720", "IMG_0001_small.jpg", "Photos/Backup"),
                    ("High", "1920x1080", "holiday.jpg", "Documents/old"),
                ],
                &[
                    ("Original", "3840x2160", "sunset.png", "Pictures/Trips"),
                    ("Very High", "3840x2160", "sunset_edited.png", "Pictures/Edits"),
                ],
                &[
                    ("Original", "1920x1080", "mountains.jpg", "Pictures"),
                    ("Very High", "1920x1080", "mountains_copy.jpg", "Pictures/Backup"),
                    ("High", "1920x1080", "mountains_hdr.jpg", "Pictures/Edits"),
                    ("Medium", "1600x900", "mountains_old.jpg", "Documents/old"),
                ],
            ];
            let mut rows = Vec::new();
            for group in groups {
                rows.push(Row::header());
                for (similarity, dimensions, name, folder) in group {
                    rows.push(Row::of(&[
                        similarity,
                        "117.19 KiB",
                        dimensions,
                        name,
                        &path(folder),
                        DATE,
                    ]));
                }
            }
            rows
        }
        Tool::SimilarVideos => grouped(
            tool,
            &[&[
                [
                    "48.2 MiB",
                    "holiday.mp4",
                    "Videos",
                    "1920x1080",
                    "62s",
                    "6214",
                    "30",
                    "h264",
                ],
                [
                    "24.9 MiB",
                    "holiday_small.mp4",
                    "Videos/export",
                    "1280x720",
                    "62s",
                    "3105",
                    "30",
                    "h264",
                ],
            ]],
        ),
        Tool::MusicDuplicates => grouped(
            tool,
            &[&[
                [
                    "117.19 KiB",
                    "song.mp3",
                    "Morning",
                    "Unicorns",
                    "2021",
                    "320",
                    "3:12",
                    "Rock",
                    "Music",
                ],
                [
                    "117.19 KiB",
                    "song_copy.mp3",
                    "Morning",
                    "Unicorns",
                    "2021",
                    "320",
                    "3:12",
                    "Rock",
                    "Music",
                ],
            ]],
        ),
        Tool::InvalidSymlinks => vec![Row::of(&[
            "old_report.pdf",
            &path("Documents"),
            &path("Documents/archive/report_2019.pdf"),
            DATE,
        ])],
        Tool::BrokenFiles => vec![Row::of(&[
            "damaged.zip",
            &path("Downloads"),
            "Archive is corrupted: invalid central directory",
            "Balanced",
            "12.04 KiB",
            DATE,
        ])],
        Tool::BadExtensions => vec![
            Row::of(&["photo.png", &path("Photos"), "png", "jpg,jpeg,jfif"]),
            Row::of(&["notes.txt", &path("Documents"), "txt", "pdf"]),
        ],
        Tool::BadNames => vec![
            Row::of(&["Report  final!!.pdf", "Report final!.pdf", &path("Documents")]),
            Row::of(&["  song.mp3", "song.mp3", &path("Music")]),
        ],
        Tool::ExifRemover => vec![Row::of(&[
            "117.19 KiB",
            "IMG_0001.jpg",
            &path("Photos/2023"),
            "GPSLatitude, GPSLongitude, Make, Model",
            DATE,
        ])],
        Tool::VideoOptimizer => vec![Row::of(&[
            "48.2 MiB",
            "holiday.mp4",
            &path("Videos"),
            "h264",
            "1920x1080",
            "1280x720",
            "62s",
            "6214",
            DATE,
        ])],
        Tool::DiskUsage | Tool::FileSearch => Vec::new(),
    }
}

/// Groups of results in `tool`'s columns but the date, with the folder under the home directory in its Path column.
fn grouped<const N: usize>(tool: Tool, groups: &[&[[&str; N]]]) -> Vec<Row> {
    let at = tool.columns().iter().position(|(column, _)| *column == Column::Path);
    let mut rows = Vec::new();
    for group in groups {
        rows.push(Row::header());
        for values in *group {
            let mut line: Vec<String> = values.iter().map(|value| (*value).to_owned()).collect();
            if let Some(folder) = at.and_then(|index| line.get_mut(index)) {
                *folder = path(folder);
            }
            line.push(DATE.to_owned());
            let refs: Vec<&str> = line.iter().map(String::as_str).collect();
            rows.push(Row::of(&refs));
        }
    }
    rows
}
