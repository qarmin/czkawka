//! The confirmations of the action buttons (Delete, Trash, Move, Save, Hardlink, Softlink, Rename, Clean,
//! Optimize), as Krokiet's popups: a title, the question, the options of Move, Clean and Optimize, OK and Cancel.
//! OK only changes the made-up results.

use czkawka_core::tools::video_optimizer::{HardwareEncoder, NoiseReductionMethod, VideoCodec};
use krokiet_zelazo_widgets::{
    controls::{BUTTON_HEIGHT, accent_button, button_in, checkbox, dialog_button, focus_line, style, text},
    tokens,
};
use zelazo::{
    app::{Element, Key, Task, ViewCx},
    ir::{
        Align, Dimension, Edges, FlexDirection, Justify, LayoutStyle, Position, Role, Size,
        tokens::{color, radius, typography},
    },
    widgets::{ElementExt, FieldLook, text_area},
};

use crate::{
    DataSource, Krokiet, Msg, Popup,
    backend::{
        self,
        files::{Outcome, Removal, Rework},
    },
    options::{Combo, DialogOption, Switch, TextField},
    selection,
};

const WIDTH: f32 = 350.0;
const TITLE_HEIGHT: f32 = 30.0;
const FOOTER_PAD: f32 = 22.0;
const TALL_FOOTER_EXTRA: f32 = 4.0;
const PLAIN_TITLE_HEIGHT: f32 = 27.0;
const PLAIN_FOOTER_HEIGHT: f32 = 48.0;
const PLAIN_BODY_PADDING: Edges<f32> = Edges {
    top: 17.0,
    right: 20.0,
    bottom: 0.0,
    left: 20.0,
};
const MANUAL_SIZE: (f32, Option<f32>) = (350.0, Some(200.0));
/// Krokiet gives the Clean EXIF popup its own width and minimum height.
const CLEAN_SIZE: (f32, Option<f32>) = (420.0, Some(200.0));
/// Krokiet's trash note runs the whole width of the popup, wider than the other questions.
const TRASH_TEXT_PADDING: Edges<f32> = Edges {
    top: 2.0,
    right: 0.0,
    bottom: 2.0,
    left: 0.0,
};
/// The space Krokiet leaves between the question and the options of Move.
const MOVE_GAP: f32 = 20.0;
const MOVE_OPTION_PITCH: f32 = 23.0;
const OPTION_PITCH: f32 = 26.0;
const TIGHT_OPTION_HEIGHT: f32 = 18.0;
const MOVE_SIZE: (f32, Option<f32>) = (500.0, Some(192.0));

/// Where the mock pretends the chosen folder of Move is: it has no folder chooser.
const MOVE_TARGET: &str = "/home/user/Moved";

/// The title and the question of a confirmation; `None` for a popup that is not one.
fn wording(popup: Popup) -> Option<(&'static str, String)> {
    Some(match popup {
        Popup::Delete => (
            "Delete items",
            "Are you sure you want to delete the selected items?".to_owned(),
        ),
        Popup::Trash => (
            "Move items to trash",
            format!(
                "Are you sure you want to move the selected items to trash?\n\n{}",
                krokiet_zelazo_widgets::i18n::fl(
                    "rust_trash_confirmation_unsupported_volumes",
                    &[],
                    "Note: not all volumes support moving to trash. For unsupported volumes, this operation will always fail.".to_owned(),
                )
            ),
        ),
        Popup::Move => (
            "Moving files",
            "Are you sure you want to move the selected items?\n ".to_owned(),
        ),
        Popup::Save => (
            "Saving results",
            "This will save results to 3 different files\n\nDo you want to continue?".to_owned(),
        ),
        Popup::Hardlink => (
            "Create hardlinks",
            "Are you sure you want to create hardlinks for the selected items?".to_owned(),
        ),
        Popup::Softlink => (
            "Create softlinks",
            "Are you sure you want to create softlinks (symlinks) for the selected items?".to_owned(),
        ),
        Popup::Rename => (
            "Renaming files",
            "Are you sure you want to rename the selected items?".to_owned(),
        ),
        Popup::Clean => (
            "Clean EXIF data",
            "Are you sure you want to remove EXIF data from the selected items?".to_owned(),
        ),
        Popup::Optimize => (
            "Re-encode videos",
            "Are you sure you want to re-encode the selected videos?".to_owned(),
        ),
        _ => return None,
    })
}

/// The open confirmation, in the middle of the window over everything.
pub fn view(app: &Krokiet, cx: &ViewCx) -> Option<Element<Msg>> {
    let popup = app.popup?;
    if let Popup::ManualPath(_) = popup {
        return Some(manual_path(app, cx));
    }
    if popup == Popup::Optimize {
        return Some(crate::optimize_dialog::view(app, cx));
    }
    let (title, mut question) = wording(popup)?;
    if popup == Popup::Move && app.checked() > 0 {
        let count = count_text(popup, app.checked(), 0);
        question = question.replacen("\n ", &format!("\n{count}\n "), 1);
    }
    let mut lines: Vec<Element<Msg>> = question
        .lines()
        .enumerate()
        .map(|(index, line)| {
            text(
                format!("dialog-question-{index}"),
                line,
                typography::BODY,
                color::ON_SURFACE,
            )
            .style(
                zelazo::ir::Style {
                    typography: Some(zelazo::ir::Token::new(typography::BODY)),
                    foreground: Some(zelazo::ir::Token::new(color::ON_SURFACE)),
                    ..zelazo::ir::Style::default()
                }
                .text_align(zelazo::ir::TextAlign::Center),
            )
        })
        .collect();
    let (checked, groups) = (app.checked(), app.groups_with_checks());
    if checked > 0 && !matches!(popup, Popup::Move | Popup::Save) {
        let count = count_text(popup, checked, groups);
        if popup.warns_all_in_group() {
            let all = app.groups_with_all_checked();
            if all > 0 {
                lines.push(text(
                    "dialog-all-in-group",
                    krokiet_zelazo_widgets::i18n::fl(
                        &format!("rust_{}_confirmation_selected_all_in_group", popup.ftl_stem()),
                        &[("groups", all.to_string())],
                        format!("All items selected in {all} groups."),
                    ),
                    typography::BODY,
                    color::ON_SURFACE,
                ));
            }
        }
        lines.push(text("dialog-count", count, typography::BODY, color::ON_SURFACE));
    }
    if popup == Popup::Move {
        lines.pop();
        lines.push(Element::container("dialog-move-gap").layout(LayoutStyle {
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(MOVE_GAP),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        }));
    }
    let options: &[DialogOption] = match popup {
        Popup::Move => &DialogOption::MOVE,
        Popup::Clean => &DialogOption::CLEAN,
        Popup::Optimize => &DialogOption::OPTIMIZE,
        _ => &[],
    };
    let option_justify = if popup == Popup::Move {
        Justify::Center
    } else {
        Justify::Start
    };
    lines.extend(
        options
            .iter()
            .map(|option| option_row_aligned(app, *option, option_justify)),
    );
    let mut ok = accent_button("dialog-ok", "OK", Msg::Confirm);
    if popup.changes_files() {
        ok = ok.destructive();
    }
    if popup == Popup::Clean {
        return Some(frame_sized(title, CLEAN_SIZE, lines, Some(ok)));
    }
    if popup == Popup::Move {
        return Some(frame_tall_footer(title, MOVE_SIZE, lines, Some(ok)));
    }
    let padding = (popup == Popup::Trash).then_some(TRASH_TEXT_PADDING);
    Some(frame_with(title, size_of(popup), lines, Some(ok), padding))
}

/// Krokiet's width and minimum height of each confirmation popup.
fn size_of(popup: Popup) -> (f32, Option<f32>) {
    match popup {
        Popup::Trash => (400.0, Some(200.0)),
        Popup::Save | Popup::Rename => (500.0, Some(150.0)),
        _ => (WIDTH, Some(150.0)),
    }
}

/// A checkbox of a confirmation with its label, across the dialog.
pub(crate) fn option_row(app: &Krokiet, option: DialogOption) -> Element<Msg> {
    option_row_aligned(app, option, Justify::Start)
}

/// An option row as tall as its checkbox, for lists that put their own spacing between rows.
pub(crate) fn tight_option_row(app: &Krokiet, option: DialogOption) -> Element<Msg> {
    option_row_pitched(app, option, Justify::Start, TIGHT_OPTION_HEIGHT)
}

fn option_row_aligned(app: &Krokiet, option: DialogOption, justify: Justify) -> Element<Msg> {
    let pitch = if justify == Justify::Center {
        MOVE_OPTION_PITCH
    } else {
        OPTION_PITCH
    };
    option_row_pitched(app, option, justify, pitch)
}

fn option_row_pitched(app: &Krokiet, option: DialogOption, justify: Justify, pitch: f32) -> Element<Msg> {
    let switch = Switch::Dialog(option);
    let key = format!("dialog-option-{}", crate::settings::slug(&switch.path()));
    Element::container(key.clone())
        .layout(LayoutStyle {
            gap: 10.0,
            align_items: Align::Center,
            justify,
            size: Size {
                width: Dimension::Percent(100.0),
                height: Dimension::Px(pitch),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(checkbox(
            &format!("{key}-box"),
            option.label(),
            app.settings.is_on(switch),
            Msg::Switch(switch),
        ))
        .child(text(
            format!("{key}-label"),
            option.label(),
            typography::BODY,
            color::ON_SURFACE,
        ))
}

fn manual_path(app: &Krokiet, cx: &ViewCx) -> Element<Msg> {
    let height =
        MANUAL_SIZE.1.unwrap_or_default() - 2.0 * DIALOG_BORDER_WIDTH - TITLE_HEIGHT - BUTTON_HEIGHT - FOOTER_PAD;
    let input = text_area(cx, "manual-path", "Path", app.manual_draft.clone())
        .look(FieldLook {
            style: style(Some(tokens::TEXT_EDIT), None, None),
            padding: Edges::all(6.0),
            height,
            ..FieldLook::default()
        })
        .build()
        .on_input(Msg::ManualDraft)
        .style(style(Some(tokens::TEXT_EDIT), None, None))
        .layout(LayoutStyle {
            size: Size {
                width: Dimension::Px(MANUAL_SIZE.0 - 2.0),
                height: Dimension::Px(height),
            },
            ..LayoutStyle::default()
        });
    let input = focus_line(cx, "manual-path", false, input);
    let ok = if app.manual_draft.trim().is_empty() {
        button_in("dialog-ok", None, "OK", (false, true), Msg::Confirm)
    } else {
        accent_button("dialog-ok", "OK", Msg::Confirm)
    };
    frame_with(
        "Please add paths one per line",
        MANUAL_SIZE,
        vec![input],
        Some(ok),
        Some(Edges::all(0.0)),
    )
}

pub const DIALOG_BORDER_WIDTH: f32 = 2.0;

/// Slint paints a popup's border over its content; a last child covering the dialog does the same here.
pub fn border_overlay(key: &str) -> Element<Msg> {
    let edge = Some(0.0);
    Element::container(format!("{key}-border"))
        .layout(LayoutStyle {
            position: Position::Absolute,
            inset: Edges {
                top: edge,
                right: edge,
                bottom: edge,
                left: edge,
            },
            ..LayoutStyle::default()
        })
        .style(style(None, Some(tokens::DIALOG_BORDER), Some(radius::LG)).border_width(DIALOG_BORDER_WIDTH))
}

/// A dialog of the given width and, when it is `Some`, height; without `ok` the footer holds only Cancel, at the end.
pub fn frame_sized(
    title: &str,
    size: (f32, Option<f32>),
    lines: Vec<Element<Msg>>,
    ok: Option<Element<Msg>>,
) -> Element<Msg> {
    frame_with(title, size, lines, ok, None)
}

/// [`frame_sized`] with the padding of the body given (the default leaves room around the lines).
fn frame_with(
    title: &str,
    size: (f32, Option<f32>),
    lines: Vec<Element<Msg>>,
    ok: Option<Element<Msg>>,
    body_padding: Option<Edges<f32>>,
) -> Element<Msg> {
    scrim(dialog_box(title, size, lines, ok, body_padding))
}

/// The dialog without the dim layer around it, as the gallery shows it.
pub fn dialog_box(
    title: &str,
    size: (f32, Option<f32>),
    lines: Vec<Element<Msg>>,
    ok: Option<Element<Msg>>,
    body_padding: Option<Edges<f32>>,
) -> Element<Msg> {
    build_dialog(title, size, lines, ok, body_padding, Look::Banded, "")
}

/// A banded dialog whose element keys carry a suffix, for pages that show several dialogs at once.
pub fn dialog_box_suffixed(
    title: &str,
    size: (f32, Option<f32>),
    lines: Vec<Element<Msg>>,
    ok: Option<Element<Msg>>,
    id_suffix: &str,
) -> Element<Msg> {
    build_dialog(title, size, lines, ok, None, Look::Banded, id_suffix)
}

/// How the dialog's footer is drawn.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// The footer is a darker band under the body.
    Banded,
    /// A banded footer that took its share of the room Krokiet's minimum height leaves over.
    TallFooter,
    /// The footer shares the body colour and the text starts at the top, as in Krokiet's own popups.
    Plain,
}

/// A banded dialog of the given size with the text centred on top, as Krokiet's Clean Outdated Cache popup.
pub fn frame_plain(
    title: &str,
    size: (f32, Option<f32>),
    lines: Vec<Element<Msg>>,
    ok: Option<Element<Msg>>,
) -> Element<Msg> {
    scrim(build_dialog(
        title,
        size,
        lines,
        ok,
        Some(PLAIN_BODY_PADDING),
        Look::Plain,
        "",
    ))
}

/// [`frame_sized`] with the taller footer of Krokiet's Move popup.
fn frame_tall_footer(
    title: &str,
    size: (f32, Option<f32>),
    lines: Vec<Element<Msg>>,
    ok: Option<Element<Msg>>,
) -> Element<Msg> {
    scrim(build_dialog(
        title,
        size,
        lines,
        ok,
        Some(Edges::symmetric(0.0, 10.0)),
        Look::TallFooter,
        "",
    ))
}

fn build_dialog(
    title: &str,
    (width, height): (f32, Option<f32>),
    lines: Vec<Element<Msg>>,
    ok: Option<Element<Msg>>,
    body_padding: Option<Edges<f32>>,
    look: Look,
    id_suffix: &str,
) -> Element<Msg> {
    let id = |name: &str| format!("{name}{id_suffix}");
    let plain = look == Look::Plain;
    let title_bar = Element::container(id("dialog-title"))
        .layout(LayoutStyle {
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(if plain { PLAIN_TITLE_HEIGHT } else { TITLE_HEIGHT }),
            },
            align_items: Align::Center,
            justify: Justify::Center,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(Some(tokens::DIALOG_TITLE), None, None))
        .child(text(
            id("dialog-title-text"),
            title,
            typography::BODY,
            color::ON_SURFACE,
        ));
    let body = Element::container(id("dialog-body"))
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            align_items: Align::Center,
            justify: if plain { Justify::Start } else { Justify::Center },
            padding: if let Some(padding) = body_padding {
                padding
            } else if height.is_some() {
                Edges::symmetric(2.0, 10.0)
            } else {
                Edges::symmetric(14.0, 10.0)
            },
            grow: 1.0,
            ..LayoutStyle::default()
        })
        .style(style(Some(tokens::DIALOG_BODY), None, None))
        .with_children(lines);
    let has_ok = ok.is_some();
    let footer = Element::container(id("dialog-footer"))
        .layout(LayoutStyle {
            justify: if has_ok { Justify::SpaceBetween } else { Justify::End },
            align_items: Align::Center,
            padding: Edges::symmetric(0.0, 10.0),
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(match look {
                    Look::Plain => PLAIN_FOOTER_HEIGHT,
                    Look::TallFooter => BUTTON_HEIGHT + FOOTER_PAD + TALL_FOOTER_EXTRA,
                    Look::Banded => BUTTON_HEIGHT + FOOTER_PAD,
                }),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(
            Some(if plain {
                tokens::DIALOG_BODY
            } else {
                tokens::DIALOG_FOOTER
            }),
            None,
            None,
        ))
        .with_children(ok)
        .child(dialog_button(
            &id("dialog-cancel"),
            None,
            "Cancel",
            true,
            Msg::ClosePopup,
        ));
    Element::new(id("dialog"), Role::Dialog)
        .named(title)
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            padding: Edges::all(DIALOG_BORDER_WIDTH),
            size: Size {
                width: Dimension::Px(width),
                height: height.map_or(Dimension::Auto, Dimension::Px),
            },
            overflow_x: zelazo::ir::Overflow::Clip,
            overflow_y: zelazo::ir::Overflow::Clip,
            ..LayoutStyle::default()
        })
        .style(
            style(Some(tokens::DIALOG_BODY), Some(tokens::DIALOG_BORDER), Some(radius::LG))
                .border_width(DIALOG_BORDER_WIDTH),
        )
        .on_key(|key, _| match key {
            Key::Escape => Some(Msg::ClosePopup),
            Key::Enter => Some(Msg::Confirm),
            _ => None,
        })
        .child(title_bar)
        .child(body)
        .child(footer)
}

/// The dim layer over the window with `dialog` in its middle.
pub fn scrim(dialog: Element<Msg>) -> Element<Msg> {
    Element::container("dialog-scrim")
        .layer(zelazo::ir::Layer::Modal)
        .layout(LayoutStyle {
            position: Position::Absolute,
            inset: Edges {
                top: Some(0.0),
                right: Some(0.0),
                bottom: Some(0.0),
                left: Some(0.0),
            },
            align_items: Align::Center,
            justify: Justify::Center,
            ..LayoutStyle::default()
        })
        .style(style(Some(tokens::BACKDROP), None, None))
        .child(dialog)
}

fn count_text(popup: Popup, checked: usize, groups: usize) -> String {
    let stem = popup.ftl_stem();
    if groups > 0 {
        krokiet_zelazo_widgets::i18n::fl(
            &format!("rust_{stem}_confirmation_number_groups"),
            &[("items", checked.to_string()), ("groups", groups.to_string())],
            format!("{checked} items selected in {groups} groups."),
        )
    } else {
        krokiet_zelazo_widgets::i18n::fl(
            &format!("rust_{stem}_confirmation_number_simple"),
            &[("items", checked.to_string())],
            format!("{checked} items selected."),
        )
    }
}

impl Popup {
    /// Krokiet's fluent key stem of the confirmation texts.
    fn ftl_stem(self) -> &'static str {
        match self {
            Self::Trash => "trash",
            Self::Move => "move",
            Self::Clean => "clean_exif",
            Self::Optimize => "optimize_video",
            Self::Hardlink => "hardlink",
            Self::Softlink => "symlink",
            Self::Rename => "rename",
            _ => "delete",
        }
    }

    fn warns_all_in_group(self) -> bool {
        matches!(self, Self::Delete | Self::Trash)
    }
}

impl Krokiet {
    /// How many groups have every row checked; 0 for a tool without groups.
    pub(crate) fn groups_with_all_checked(&self) -> usize {
        if !self.tool.has_groups() {
            return 0;
        }
        let (mut all, mut open, mut any) = (0, false, false);
        let mut every = true;
        for row in self.rows() {
            if row.header {
                if open && any && every {
                    all += 1;
                }
                (open, any, every) = (true, false, true);
            } else {
                any = true;
                every &= row.checked;
            }
        }
        if open && any && every {
            all += 1;
        }
        all
    }

    /// How many groups hold a checked row, for the confirmation; 0 for a tool without groups.
    pub(crate) fn groups_with_checks(&self) -> usize {
        if !self.tool.has_groups() {
            return 0;
        }
        let mut groups = 0;
        let mut counted = false;
        for row in self.rows() {
            if row.header {
                counted = false;
            } else if row.checked && !counted {
                groups += 1;
                counted = true;
            }
        }
        groups
    }

    /// OK in a confirmation. The mock changes its made-up results as the real ones would and nothing on disk; the real
    /// source removes the checked files on a worker and the rows go when it reports.
    pub(crate) fn confirm(&mut self) -> Task<Msg> {
        let Some(popup) = self.popup.take() else {
            return Task::none();
        };
        if popup == Popup::CleanCache {
            self.popup = Some(Popup::Settings);
            if self.source == DataSource::Real {
                return Task::run(|| Msg::Note(crate::cache_info::clean_outdated()));
            }
            self.messages
                .push("Cleaned the outdated cache: 0 entries removed (mock)".to_owned());
            return Task::none();
        }
        if let Popup::ManualPath(included) = popup {
            let path = std::mem::take(&mut self.manual_draft);
            let paths = path
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(str::to_owned)
                .collect();
            self.paths_chosen(included, Ok(paths));
            return Task::none();
        }
        if self.source == DataSource::Real {
            return self.confirm_real(popup);
        }
        let (grouped, checked) = (self.tool.has_groups(), self.checked());
        let gone = popup.changes_files();
        if gone && let Some(rows) = self.rows_mut() {
            selection::remove(rows, |row| row.checked, grouped);
        }
        self.nav = krokiet_zelazo_widgets::navigation::Navigation::default();
        let done = match popup {
            Popup::Trash => format!("Moved to trash {checked} items"),
            Popup::Move => {
                let copy = self.settings.is_on(Switch::Dialog(DialogOption::Copy));
                format!(
                    "{} {checked} items to {MOVE_TARGET}",
                    if copy { "Copied" } else { "Moved" }
                )
            }
            Popup::Save => "Saved results to 3 files".to_owned(),
            Popup::Hardlink => format!("Created hardlinks for {checked} items"),
            Popup::Softlink => format!("Created softlinks for {checked} items"),
            Popup::Rename => format!("Renamed {checked} items"),
            Popup::Clean => format!("Removed EXIF data from {checked} items"),
            Popup::Optimize => format!("Re-encoded {checked} videos"),
            _ => format!("Deleted {checked} items"),
        };
        self.messages.push(format!("{done} (mock: nothing on disk changed)"));
        Task::none()
    }

    fn confirm_real(&mut self, popup: Popup) -> Task<Msg> {
        let removal = match popup {
            Popup::Delete => Removal::Permanent,
            Popup::Trash => Removal::Trash,
            Popup::Hardlink => return self.rework(Rework::Hardlink),
            Popup::Softlink => return self.rework(Rework::Softlink),
            Popup::Rename if self.tool == crate::data::Tool::BadNames => return self.rework(Rework::FixName),
            Popup::Rename => return self.rework(Rework::FixExtension),
            Popup::Move => return self.relocate(),
            Popup::Save => return self.save_results(),
            Popup::Optimize if self.settings.pick(Combo::OptimizerMode, [true, false]) == Some(true) => {
                let reencode = self
                    .settings
                    .is_on(Switch::Dialog(DialogOption::CropReencode))
                    .then(|| {
                        let codec = self
                            .settings
                            .pick(
                                Combo::VideoCodec,
                                [VideoCodec::H265, VideoCodec::H264, VideoCodec::Vp9, VideoCodec::Av1],
                            )
                            .unwrap_or(VideoCodec::H265);
                        (codec, self.settings.number(TextField::VideoQuality).unwrap_or(23))
                    });
                return self.rework(Rework::Crop {
                    overwrite: self.settings.is_on(Switch::Dialog(DialogOption::OptimizeOverwrite)),
                    reencode,
                });
            }
            Popup::Optimize => {
                let on = |option| self.settings.is_on(Switch::Dialog(option));
                let codec = self
                    .settings
                    .pick(
                        Combo::VideoCodec,
                        [VideoCodec::H265, VideoCodec::H264, VideoCodec::Vp9, VideoCodec::Av1],
                    )
                    .unwrap_or(VideoCodec::H265);
                return self.rework(Rework::Optimize(backend::files::Encoding {
                    fail_if_bigger: on(DialogOption::FailIfBigger),
                    overwrite: on(DialogOption::OptimizeOverwrite),
                    limit_size: on(DialogOption::LimitSize),
                    limit_fps: on(DialogOption::LimitFps),
                    codec,
                    quality: self.settings.number(TextField::VideoQuality).unwrap_or(23),
                    hardware: self
                        .settings
                        .pick(
                            Combo::HardwareEncoder,
                            [
                                HardwareEncoder::None,
                                HardwareEncoder::Nvenc,
                                HardwareEncoder::Vaapi,
                                HardwareEncoder::Qsv,
                                HardwareEncoder::VideoToolbox,
                                HardwareEncoder::Amf,
                            ],
                        )
                        .unwrap_or_default(),
                    noise_reduction: if self
                        .settings
                        .pick(Combo::NoiseReduction, [false, true])
                        .unwrap_or(false)
                    {
                        NoiseReductionMethod::Hqdn3d
                    } else {
                        NoiseReductionMethod::None
                    },
                    noise_strength: self.settings.number(TextField::NoiseStrength).unwrap_or(5),
                    max_size: (
                        self.settings.number(TextField::OptimizeMaxWidth).unwrap_or(1920),
                        self.settings.number(TextField::OptimizeMaxHeight).unwrap_or(1920),
                    ),
                    max_fps: self.settings.number(TextField::OptimizeMaxFps).unwrap_or(60),
                    custom_command: on(DialogOption::CustomCommand)
                        .then(|| self.settings.text(TextField::CustomFfmpeg).trim().to_owned())
                        .filter(|command| !command.is_empty()),
                }));
            }
            Popup::Clean => {
                return self.rework(Rework::CleanExif {
                    overwrite: self.settings.is_on(Switch::Dialog(DialogOption::CleanOverwrite)),
                });
            }
            other => {
                self.messages.push(format!(
                    "{other:?}: not available in this port yet, nothing was changed"
                ));
                return Task::none();
            }
        };
        let tool = self.tool;
        let paths: Vec<String> = self
            .rows()
            .iter()
            .filter(|row| row.checked && !row.header)
            .map(|row| selection::full_path(tool, row))
            .collect();
        if paths.is_empty() {
            self.messages.push(krokiet_zelazo_widgets::i18n::fl(
                "rust_no_files_deleted",
                &[],
                "No files or folders selected for deletion".to_owned(),
            ));
            return Task::none();
        }
        Task::run(move || Msg::ActionDone(removal, backend::files::remove(paths, removal)))
    }

    /// Links the checked files of each group to its first unchecked one, or fixes the extensions of the checked ones.
    fn rework(&mut self, rework: Rework) -> Task<Msg> {
        let tool = self.tool;
        let checked = |row: &&crate::data::Row| row.checked && !row.header;
        let rows = self.rows();
        if let Rework::Optimize(encoding) = rework.clone() {
            let files: Vec<String> = rows
                .iter()
                .filter(checked)
                .map(|row| selection::full_path(tool, row))
                .collect();
            if files.is_empty() {
                return Task::none();
            }
            return Task::run(move || Msg::ReworkDone(rework, backend::files::optimize(files, encoding)));
        }
        if let Rework::Crop { overwrite, reencode } = rework {
            let codec = selection::column(tool, crate::data::Column::Codec);
            let jobs: Vec<backend::files::CropJob> = rows
                .iter()
                .filter(checked)
                .filter_map(|row| {
                    row.crop.map(|crop| {
                        (
                            selection::full_path(tool, row),
                            selection::value(row, codec).into_owned(),
                            crop,
                        )
                    })
                })
                .collect();
            if jobs.is_empty() {
                return Task::none();
            }
            return Task::run(move || Msg::ReworkDone(rework, backend::files::crop(jobs, overwrite, reencode)));
        }
        if let Rework::CleanExif { overwrite } = rework {
            let files: Vec<String> = rows
                .iter()
                .filter(checked)
                .map(|row| selection::full_path(tool, row))
                .collect();
            if files.is_empty() {
                return Task::none();
            }
            return Task::run(move || Msg::ReworkDone(rework, backend::files::clean_exif(files, overwrite)));
        }
        if rework == Rework::FixName {
            let new_name = selection::column(tool, crate::data::Column::NewName);
            let files: Vec<(String, String)> = rows
                .iter()
                .filter(checked)
                .map(|row| {
                    (
                        selection::full_path(tool, row),
                        selection::value(row, new_name).into_owned(),
                    )
                })
                .collect();
            if files.is_empty() {
                self.messages.push(krokiet_zelazo_widgets::i18n::fl(
                    "rust_no_files_renamed",
                    &[],
                    "No files or folders selected for renaming".to_owned(),
                ));
                return Task::none();
            }
            return Task::run(move || Msg::ReworkDone(rework, backend::files::rename_to(files)));
        }
        if rework == Rework::FixExtension {
            let proper = selection::column(tool, crate::data::Column::ProperExtension);
            let files: Vec<(String, String)> = rows
                .iter()
                .filter(checked)
                .map(|row| {
                    (
                        selection::full_path(tool, row),
                        selection::value(row, proper).into_owned(),
                    )
                })
                .collect();
            if files.is_empty() {
                return Task::none();
            }
            return Task::run(move || Msg::ReworkDone(rework, backend::files::fix_extensions(files)));
        }
        let mut pairs = Vec::new();
        for group in rows.split(|row| row.header) {
            let Some(original) = group.iter().find(|row| !row.checked) else {
                continue;
            };
            let original = selection::full_path(tool, original);
            pairs.extend(
                group
                    .iter()
                    .filter(|row| row.checked)
                    .map(|row| (original.clone(), selection::full_path(tool, row))),
            );
        }
        if pairs.is_empty() {
            let (key, english) = if rework == Rework::Softlink {
                ("rust_no_files_symlinked", "No files or folders selected for symlinking")
            } else {
                (
                    "rust_no_files_hardlinked",
                    "No files or folders selected for hardlinking",
                )
            };
            self.messages
                .push(krokiet_zelazo_widgets::i18n::fl(key, &[], english.to_owned()));
            return Task::none();
        }
        Task::run(move || Msg::ReworkDone(rework.clone(), backend::files::link(pairs, &rework)))
    }

    fn save_results(&mut self) -> Task<Msg> {
        if let Some(saver) = self.savers.get(&self.tool).cloned() {
            return Task::run(move || {
                let folder = std::env::current_dir().map_err(|error| error.to_string())?;
                let shown = folder.display().to_string();
                saver
                    .save(&shown)
                    .map(|()| shown.clone())
                    .map_err(|error| format!("Failed to save results to folder \"{shown}\", reason {error}"))
            })
            .map(Msg::Saved);
        }
        let columns: Vec<&str> = self.tool.columns().iter().map(|(column, _)| column.as_str()).collect();
        let name = format!("results_{}", self.tool.key());
        let outcome = std::env::current_dir()
            .map_err(|error| error.to_string())
            .and_then(|directory| backend::files::save_results(&directory, &name, &columns, self.rows()));
        match outcome {
            Ok(files) => {
                let names: Vec<String> = files.iter().map(|path| path.display().to_string()).collect();
                self.messages.push(format!("Saved results to {}", names.join(", ")));
            }
            Err(error) => self.messages.push(error),
        }
        Task::none()
    }

    fn relocate(&mut self) -> Task<Msg> {
        let tool = self.tool;
        let paths: Vec<String> = self
            .rows()
            .iter()
            .filter(|row| row.checked && !row.header)
            .map(|row| selection::full_path(tool, row))
            .collect();
        if paths.is_empty() {
            self.messages.push(krokiet_zelazo_widgets::i18n::fl(
                "rust_no_files_moved",
                &[],
                "No files or folders selected for moving".to_owned(),
            ));
            return Task::none();
        }
        let option = |option| self.settings.is_on(Switch::Dialog(option));
        let placement = backend::files::Placement {
            copy: option(DialogOption::Copy),
            preserve_folders: option(DialogOption::PreserveFolders),
            rename_on_conflict: option(DialogOption::RenameOnConflict),
        };
        let rework = if placement.copy { Rework::Copy } else { Rework::Move };
        Task::run(move || {
            let target = match backend::files::choose("Choose the destination folder", true, false) {
                Ok(mut chosen) => chosen.pop(),
                Err(error) => {
                    let outcome = Outcome {
                        errors: vec![error],
                        ..Outcome::default()
                    };
                    return Msg::ReworkDone(rework, outcome);
                }
            };
            let Some(target) = target else {
                let outcome = Outcome {
                    errors: vec!["No folder chosen, nothing was moved".to_owned()],
                    ..Outcome::default()
                };
                return Msg::ReworkDone(rework, outcome);
            };
            Msg::ReworkDone(
                rework,
                backend::files::relocate(paths, std::path::Path::new(&target), placement),
            )
        })
    }

    pub(crate) fn finish_rework(&mut self, rework: &Rework, outcome: Outcome) {
        let (tool, grouped) = (self.tool, self.tool.has_groups());
        if matches!(rework, Rework::FixExtension | Rework::FixName | Rework::Move) {
            let done: std::collections::HashSet<&str> = outcome.done.iter().map(String::as_str).collect();
            if let Some(rows) = self.rows_mut() {
                selection::remove(
                    rows,
                    |row| !row.header && done.contains(selection::full_path(tool, row).as_str()),
                    grouped,
                );
            }
            self.nav = krokiet_zelazo_widgets::navigation::Navigation::default();
        }
        let (key, done_name, verb) = match rework {
            Rework::Hardlink => ("rust_hardlink_summary", "hardlinked", "Hardlinked"),
            Rework::Softlink => ("rust_symlink_summary", "symlinked", "Symlinked"),
            Rework::FixExtension | Rework::FixName => ("rust_rename_summary", "renamed", "Renamed"),
            Rework::Move => ("rust_move_summary", "moved", "Moved"),
            Rework::Copy => ("rust_move_summary", "moved", "Copied"),
            Rework::Optimize(_) | Rework::Crop { .. } => ("rust_optimize_video_summary", "optimized", "Optimized"),
            Rework::CleanExif { .. } => ("rust_clean_exif_summary", "cleaned", "Cleaned EXIF from"),
        };
        self.messages.push(summary_line(
            key,
            done_name,
            verb,
            outcome.done.len(),
            outcome.errors.len(),
        ));
        self.messages.extend(outcome.errors);
    }

    /// The worker removed what it could: those rows leave the list, the failures go to the messages.
    pub(crate) fn finish_removal(&mut self, removal: Removal, outcome: Outcome) {
        let (tool, grouped) = (self.tool, self.tool.has_groups());
        let done: std::collections::HashSet<&str> = outcome.done.iter().map(String::as_str).collect();
        if let Some(rows) = self.rows_mut() {
            selection::remove(
                rows,
                |row| !row.header && done.contains(selection::full_path(tool, row).as_str()),
                grouped,
            );
        }
        self.nav = krokiet_zelazo_widgets::navigation::Navigation::default();
        let verb = match removal {
            Removal::Permanent => "Deleted",
            Removal::Trash => "Moved to trash",
        };
        self.messages.push(summary_line(
            "rust_delete_summary",
            "deleted",
            verb,
            outcome.done.len(),
            outcome.errors.len(),
        ));
        self.messages.extend(outcome.errors);
    }
}

/// "Deleted 3 items, failed to remove 1 items, out of 4 items" in the chosen language, as Krokiet words it.
fn summary_line(key: &str, done_name: &str, verb: &str, done: usize, failed: usize) -> String {
    krokiet_zelazo_widgets::i18n::fl(
        key,
        &[
            (done_name, done.to_string()),
            ("failed", failed.to_string()),
            ("total", (done + failed).to_string()),
        ],
        format!("{verb} {done} items, failed {failed}, out of {} items", done + failed),
    )
}

impl Popup {
    /// Whether OK changes files on disk in the real Krokiet, so an explorer must not press it there.
    fn changes_files(self) -> bool {
        matches!(
            self,
            Self::Delete | Self::Trash | Self::Move | Self::Rename | Self::Clean | Self::Optimize
        )
    }
}
