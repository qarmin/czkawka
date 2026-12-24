//! The Search, Tools and Cache sections of the settings, row for row as Krokiet shows them.

use krokiet_zelazo_widgets::{
    controls::{checkbox, dialog_button, fixed, focus_line, style, text, with_clear_button},
    slider::slider,
    tokens,
};
use zelazo::{
    app::{Element, ViewCx},
    ir::{
        Align, Dimension, Edges, FlexDirection, Justify, LayoutStyle, Overflow, Size,
        tokens::{color, radius, typography},
    },
    widgets::{ElementExt, text_input},
};

use crate::{
    Msg,
    data::Tool,
    options::{Pick, Search, Selector, Switch, TextField, ToolOption},
    settings::{SettingsState, hint, row, slug, toggle_row},
    tool_options::{SliderEnd, SliderSpec},
    tool_settings::{slider_row, value_box},
};

const ITEM: f32 = 30.0;
const LABEL_COLUMN: f32 = 144.0;
const VISIBLE_COLUMNS: usize = 3;
/// The columns of the Select Popup options, as wide as in Krokiet so the checkboxes line up.
const PICK_COLUMNS: [f32; 4] = [126.0, 126.0, 142.0, 142.0];

/// A centred section header of 17 px.
pub fn header(key: &str, title: &str) -> Element<Msg> {
    Element::container(format!("{key}-box"))
        .layout(LayoutStyle {
            justify: Justify::Center,
            align_items: Align::Center,
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(ITEM),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(text(key, title, tokens::HEADER, color::ON_SURFACE))
}

/// A one-line edit field that grows to the end of its row.
pub fn field(cx: &ViewCx, state: &SettingsState, which: TextField, enabled: bool) -> Element<Msg> {
    let key = format!("setting-{}", which.as_str());
    let input = text_input(cx, &key, which.as_str(), state.text(which))
        .disabled(!enabled)
        .build()
        .on_input(move |value| Msg::SettingText(which, value))
        .layout(LayoutStyle {
            grow: 1.0,
            basis: Dimension::Px(0.0),
            align_items: Align::Center,
            padding: Edges::symmetric(0.0, 11.0),
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(ITEM),
            },
            overflow_x: Overflow::Clip,
            ..LayoutStyle::default()
        })
        .style(style(
            Some(if enabled {
                tokens::POPUP_ITEM
            } else {
                tokens::FIELD_DISABLED
            }),
            Some(tokens::DIALOG_FIELD_BORDER),
            Some(radius::SM),
        ));
    let filled = enabled && !state.text(which).is_empty();
    let input = with_clear_button(
        cx,
        &key,
        (false, filled),
        Msg::cleared(&key, Msg::SettingText(which, String::new())),
        input,
    );
    focus_line(cx, &key, false, input)
}

fn labelled_field(cx: &ViewCx, state: &SettingsState, label: &str, which: TextField) -> Element<Msg> {
    let key = which.as_str();
    row(
        key,
        vec![
            text(format!("{key}-label"), label, typography::BODY, color::ON_SURFACE),
            field(cx, state, which, true),
        ],
    )
}

const THUMBNAIL_PERCENT: (u32, u32) = (1, 99);
const THUMBNAIL_TILES: (u32, u32) = (2, 6);

fn slider_field(cx: &ViewCx, state: &SettingsState, spec: &SliderSpec) -> Element<Msg> {
    let spec = *spec;
    let key = spec.field.as_str();
    let position = spec.position(state.number::<f64>(spec.field).unwrap_or(0.0));
    slider_row(row(
        key,
        vec![
            text(format!("{key}-label"), spec.label, typography::BODY, color::ON_SURFACE),
            slider(
                &format!("{key}-slider"),
                spec.label,
                position as f32,
                (spec.range.0 as f32, spec.range.1 as f32),
                move |chosen| Msg::SettingText(spec.field, spec.stored(chosen)),
            ),
            value_box(cx, key, spec.shown(position), &spec.shown(spec.range.1)),
        ],
    ))
}

/// 0 means every core, as in Krokiet's `ThreadSliderComponent`.
fn thread_slider(cx: &ViewCx, state: &SettingsState) -> Element<Msg> {
    let cores = std::thread::available_parallelism().map_or(1, usize::from) as u32;
    let key = TextField::Threads.as_str();
    let position = (state.number::<f64>(TextField::Threads).unwrap_or(0.0).max(0.0) as u32).min(cores);
    let shown = |position: u32| {
        if position == 0 {
            format!("All ({cores}/{cores})")
        } else {
            format!("{position}/{cores}")
        }
    };
    slider_row(row(
        key,
        vec![
            text(
                format!("{key}-label"),
                "Thread number",
                typography::BODY,
                color::ON_SURFACE,
            ),
            slider(
                &format!("{key}-slider"),
                "Thread number",
                position as f32,
                (0.0, cores as f32),
                |chosen| Msg::SettingText(TextField::Threads, format!("{}", chosen.round())),
            ),
            value_box(cx, key, shown(position), &shown(0)),
        ],
    ))
}

/// A checkbox with its label, `width` wide or as wide as the label, for the grids of options.
fn choice(state: &SettingsState, switch: Switch, width: Option<f32>) -> Element<Msg> {
    let key = format!("setting-{}", slug(&switch.path()));
    let label = switch.label();
    Element::container(key.clone())
        .layout(LayoutStyle {
            gap: 12.0,
            align_items: Align::Center,
            size: Size {
                width: width.map_or(Dimension::Auto, Dimension::Px),
                height: Dimension::Px(ITEM),
            },
            shrink: 0.0,
            overflow_x: Overflow::Clip,
            ..LayoutStyle::default()
        })
        .child(checkbox(
            &format!("{key}-box"),
            label,
            state.is_on(switch),
            Msg::Switch(switch),
        ))
        .child(text(format!("{key}-label"), label, typography::BODY, color::ON_SURFACE))
}

pub fn selection(state: &SettingsState) -> Vec<Element<Msg>> {
    let mut rows = vec![header("select-options-header", "Select Popup Options")];
    for &selector in Selector::ALL {
        let name = selector.as_str();
        let mut cells = vec![
            Element::container(format!("select-{}-name", slug(name)))
                .layout(LayoutStyle {
                    size: fixed(LABEL_COLUMN, ITEM),
                    align_items: Align::Center,
                    shrink: 0.0,
                    ..LayoutStyle::default()
                })
                .child(text(
                    format!("select-{}-label", slug(name)),
                    name,
                    typography::BODY,
                    color::ON_SURFACE,
                )),
        ];
        for (pick, width) in Pick::ALL.iter().zip(PICK_COLUMNS) {
            cells.push(choice(state, Switch::Select(selector, *pick), Some(width)));
        }
        rows.push(row(&format!("select-{}", slug(name)), cells).layout(LayoutStyle {
            gap: 0.0,
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(ITEM),
            },
            align_items: Align::Center,
            shrink: 0.0,
            ..LayoutStyle::default()
        }));
    }
    rows
}

pub fn search(cx: &ViewCx, state: &SettingsState) -> Vec<Element<Msg>> {
    let mut rows = vec![header("search-header", "Search settings")];
    rows.push(labelled_field(cx, state, "Excluded item:", TextField::ExcludedItems));
    rows.push(labelled_field(
        cx,
        state,
        "Allowed extensions:",
        TextField::AllowedExtensions,
    ));
    rows.push(labelled_field(
        cx,
        state,
        "Excluded extensions:",
        TextField::ExcludedExtensions,
    ));
    rows.push(row(
        "file-size",
        vec![
            text(
                "file-size-label",
                "File Size(Kilobytes)",
                typography::BODY,
                color::ON_SURFACE,
            ),
            Element::container("file-size-gap").layout(LayoutStyle {
                size: fixed(12.0, 1.0),
                shrink: 0.0,
                ..LayoutStyle::default()
            }),
            text("file-size-min-label", "Min:", typography::BODY, color::ON_SURFACE),
            field(cx, state, TextField::MinimumSize, true),
            text("file-size-max-label", "Max:", typography::BODY, color::ON_SURFACE),
            field(cx, state, TextField::MaximumSize, true),
        ],
    ));
    for option in [Search::Recursive, Search::OtherFilesystems, Search::HideHardLinks] {
        rows.push(toggle_row(state, Switch::Search(option), true));
    }
    rows.push(hint("hard-links-hint", "Hide hard links to same files in results"));
    rows.push(thread_slider(cx, state));
    rows
}

pub fn thumbnails(cx: &ViewCx, state: &SettingsState) -> Vec<Element<Msg>> {
    vec![
        header("thumbnails-header", "Video Thumbnails"),
        toggle_row(state, Switch::Tools(ToolOption::GenerateThumbnails), true),
        toggle_row(state, Switch::Tools(ToolOption::ClearUnusedThumbnails), true),
        slider_field(
            cx,
            state,
            &SliderSpec {
                label: "Thumbnail position in video (%)",
                field: TextField::ThumbnailPosition,
                range: THUMBNAIL_PERCENT,
                scale: 1.0,
                end: SliderEnd::Percent,
            },
        ),
        toggle_row(state, Switch::Tools(ToolOption::GenerateGrid), true),
        hint(
            "grid-hint",
            "Generating multiple images in grid is a lot slower than generating single thumbnail",
        ),
        slider_field(
            cx,
            state,
            &SliderSpec {
                label: "Number of tiles per side in thumbnail grid",
                field: TextField::ThumbnailTiles,
                range: THUMBNAIL_TILES,
                scale: 1.0,
                end: SliderEnd::Bare,
            },
        ),
        hint(
            "tiles-hint",
            "Number of thumbnail tiles per side in the grid. For example, selecting 2 creates a 2 x 2 grid, resulting in a single thumbnail composed of 4 images.",
        ),
    ]
}

pub fn tools(cx: &ViewCx, state: &SettingsState) -> Vec<Element<Msg>> {
    let mut rows = vec![header("visible-tools-header", "Visible tools")];
    for (index, line) in Tool::ALL.chunks(VISIBLE_COLUMNS).enumerate() {
        let cells = line
            .iter()
            .map(|tool| {
                Element::container(format!("visible-cell-{}", tool.key()))
                    .layout(LayoutStyle {
                        grow: 1.0,
                        basis: Dimension::Px(0.0),
                        ..LayoutStyle::default()
                    })
                    .child(choice(state, Switch::Visible(*tool), Some(190.0)))
            })
            .chain((line.len()..VISIBLE_COLUMNS).map(|filler| {
                Element::container(format!("visible-filler-{index}-{filler}")).layout(LayoutStyle {
                    grow: 1.0,
                    basis: Dimension::Px(0.0),
                    ..LayoutStyle::default()
                })
            }))
            .collect();
        rows.push(row(&format!("visible-tools-{index}"), cells).layout(LayoutStyle {
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(ITEM + 2.0),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        }));
    }
    rows.push(header("duplicates-header", "Duplicate Files"));
    rows.push(toggle_row(state, Switch::Tools(ToolOption::DuplicatePreview), true));
    rows.push(labelled_field(
        cx,
        state,
        "Minimal size of cached files - Hash (KB)",
        TextField::HashMinimum,
    ));
    rows.push(toggle_row(state, Switch::Tools(ToolOption::UsePrehash), true));
    rows.push(labelled_field(
        cx,
        state,
        "Minimal size of cached files - Prehash (KB)",
        TextField::PrehashMinimum,
    ));
    rows.push(header("similar-images-header", "Similar Images tool"));
    rows.push(toggle_row(state, Switch::Tools(ToolOption::ImagesPreview), true));
    rows.push(header("similar-videos-header", "Similar Videos tool"));
    rows.push(toggle_row(state, Switch::Tools(ToolOption::VideosPreview), true));
    rows.push(hint(
        "video-preview-hint",
        "Preview is visible only when \"Generate thumbnails\" is enabled, or when a thumbnail has already been generated.",
    ));
    rows
}

fn wide_layout() -> LayoutStyle {
    LayoutStyle {
        grow: 1.0,
        basis: Dimension::Px(0.0),
        size: Size {
            width: Dimension::Auto,
            height: Dimension::Px(32.0),
        },
        align_items: Align::Center,
        justify: Justify::Center,
        ..LayoutStyle::default()
    }
}

pub fn cache(state: &SettingsState) -> Vec<Element<Msg>> {
    let line = |key: &str, content: &str| {
        Element::container(format!("{key}-box"))
            .layout(LayoutStyle {
                justify: Justify::Center,
                size: Size {
                    width: Dimension::Auto,
                    height: Dimension::Px(ITEM + 5.0),
                },
                align_items: Align::Center,
                shrink: 0.0,
                ..LayoutStyle::default()
            })
            .child(text(key, content, tokens::HEADER, color::ON_SURFACE))
    };
    let sizes = state.cache_info.map_or_else(
        || {
            [
                "Cache files size: 2.32 KiB, number of files: 2".to_owned(),
                "Video thumbnails size: 0 B, number of files: 0".to_owned(),
                "Log files size: 15.22 KiB, number of files: 1".to_owned(),
            ]
        },
        |info| info.lines(),
    );
    let open = |key: &str, label: &str, which: crate::cache_info::Folder, mock: &str| {
        let message = if state.cache_info.is_some() {
            Msg::OpenFolder(which)
        } else {
            Msg::Note(mock.to_owned())
        };
        dialog_button(key, None, label, true, message).layout(wide_layout())
    };
    vec![
        header("cache-header", "Cache Settings"),
        toggle_row(state, Switch::Search(Search::UseCache), true),
        toggle_row(state, Switch::Search(Search::JsonCache), true),
        toggle_row(state, Switch::Search(Search::DeleteOutdated), true),
        hint(
            "outdated-hint",
            "When enabled, the app will verify during cache loading (at most once per week) whether the cached records \
             still point to existing and unmodified files/data",
        ),
        Element::container("clean-cache-row")
            .layout(LayoutStyle {
                shrink: 0.0,
                ..LayoutStyle::default()
            })
            .child(
                dialog_button(
                    "clean-cache",
                    None,
                    "Clean outdated cache",
                    true,
                    Msg::Open(crate::Popup::CleanCache),
                )
                .layout(wide_layout()),
            ),
        line("cache-size", &sizes[0]),
        line("thumbnails-size", &sizes[1]),
        line("log-size", &sizes[2]),
        Element::container("cache-folders")
            .layout(LayoutStyle {
                gap: 20.0,
                direction: FlexDirection::Row,
                shrink: 0.0,
                ..LayoutStyle::default()
            })
            .child(open(
                "open-config",
                "Open config folder",
                crate::cache_info::Folder::Config,
                "Would open ~/.config/czkawka in the file manager (mock: nothing is opened)",
            ))
            .child(open(
                "open-cache",
                "Open cache folder",
                crate::cache_info::Folder::Cache,
                "Would open ~/.cache/czkawka in the file manager (mock: nothing is opened)",
            )),
    ]
}
