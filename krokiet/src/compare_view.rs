//! What Compare shows: the buttons, the two pictures in the chosen view, the info bar and the group's thumbnails.

use zelazo::{
    app::{Element, ViewCx},
    ir::{
        Align, Dimension, Edges, Effects, FlexDirection, Justify, LayoutStyle, Overflow, Position, Size, Style,
        tokens::{color, radius, typography},
    },
    widgets::with_tooltip,
};

use crate::{
    Krokiet, Msg,
    compare::{CompareMsg, CompareState, Picture, View, groups, pictures},
    compare_images::Preview as Diff,
    data::{Column, Tool},
    widgets::{
        controls::{button, checked_button, fixed, style, text, text_line},
        i18n::tr,
        icons::Icon,
        slider::slider,
        table::elide,
        tokens,
    },
};

const TIP_SET_LEFT: &str = "Show on the left";
const TIP_TOGGLE: &str = "Select or unselect for the action";
const TIP_SET_RIGHT: &str = "Show on the right";
const STAGE: &str = "compare-stage";
/// Under the difference, as in the original: plain black.
const DIFF_BACKGROUND: &str = "#000000";
const LOADING_WIDTH: f32 = 300.0;
const LOADING_HEIGHT: f32 = 180.0;
const FRAME_WIDTH: f32 = 2.0;
const PANE_FRAME_WIDTH: f32 = 3.0;
const TOOLBAR_HEIGHT: f32 = 32.0;
const PANE_PADDING: f32 = 2.0;
const PANE_SEAM: f32 = 1.0;
const CORNER_BUTTON_WIDTH: f32 = 38.0;
const CORNER_BUTTON_HEIGHT: f32 = 34.0;
const CORNER_INSET: f32 = 6.0;
const INFO_ROW_HEIGHT: f32 = 18.0;
const INFO_ROW_GAP: f32 = 2.0;
const INFO_PADDING: f32 = 6.0;
const INFO_VALUE_PADDING: f32 = 8.0;
const INFO_LABEL_PADDING: f32 = 12.0;
const THUMB_WIDTH: f32 = 125.0;
const CHECK_BUTTON_WIDTH: f32 = 38.0;
const NAME_HEIGHT: f32 = 28.0;
const THUMB_HEIGHT: f32 = 90.0;

/// `width` by `height` at `left`, `top` of the parent.
fn placed(left: f32, top: f32, width: f32, height: f32) -> LayoutStyle {
    LayoutStyle {
        position: Position::Absolute,
        inset: Edges {
            top: Some(top),
            left: Some(left),
            right: None,
            bottom: None,
        },
        size: fixed(width.max(0.0), height.max(0.0)),
        ..LayoutStyle::default()
    }
}

/// The largest rect of the pictures' shape that fits `width` by `height`, centred in it: the `contain` fit.
pub(crate) fn contain(width: f32, height: f32, (picture_width, picture_height): (u32, u32)) -> (f32, f32, f32, f32) {
    let (picture_width, picture_height) = (picture_width.max(1) as f32, picture_height.max(1) as f32);
    let scale = (width / picture_width).min(height / picture_height).max(0.0);
    let (fit_width, fit_height) = (picture_width * scale, picture_height * scale);
    (
        (width - fit_width) / 2.0,
        (height - fit_height) / 2.0,
        fit_width,
        fit_height,
    )
}

pub(crate) fn picture(
    key: String,
    source: Option<&str>,
    (left, top, width, height): (f32, f32, f32, f32),
) -> Element<Msg> {
    match source {
        Some(source) => Element::image(key, source.to_owned()).layout(placed(left, top, width, height)),
        None => Element::container(key).layout(placed(left, top, width, height)),
    }
}

/// `contain` inside the 2 px frame of a pane, as a rect of the pane.
fn fitted(width: f32, height: f32, size: (u32, u32)) -> (f32, f32, f32, f32) {
    let fit = contain(width - 4.0, height - 4.0, size);
    (fit.0 + 2.0, fit.1 + 2.0, fit.2, fit.3)
}

fn compare(msg: CompareMsg) -> Msg {
    Msg::Compare(msg)
}

fn toolbar(state: CompareState, groups: usize) -> Element<Msg> {
    let spacer = |key: &str| {
        Element::container(key.to_owned()).layout(LayoutStyle {
            grow: 1.0,
            ..LayoutStyle::default()
        })
    };
    let view = |key: &str, icon: Icon, label: &str, view: View| {
        checked_button(
            key,
            Some(icon),
            label,
            state.view == view,
            compare(CompareMsg::View(view)),
        )
    };
    Element::container("compare-toolbar")
        .layout(LayoutStyle {
            gap: 5.0,
            wrap: true,
            min_size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(TOOLBAR_HEIGHT),
            },
            align_items: Align::Center,
            overflow_x: Overflow::Clip,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(button(
            "compare-prev",
            Some(Icon::ComparePrev),
            "Prev Group",
            state.group > 0,
            compare(CompareMsg::Group(false)),
        ))
        .child(spacer("compare-spacer-left"))
        .child(button(
            "compare-swap",
            Some(Icon::CompareSwap),
            "Swap",
            true,
            compare(CompareMsg::Swap),
        ))
        .child(checked_button(
            "compare-info",
            Some(Icon::Info),
            "Info",
            state.info,
            compare(CompareMsg::Info),
        ))
        .child(view("compare-diff", Icon::CompareDiff, "Diff", View::Diff))
        .child(view("compare-split", Icon::CompareSplit, "Split", View::Split))
        .child(view("compare-overlay", Icon::CompareOverlay, "Overlay", View::Overlay))
        .child(button(
            "compare-back",
            Some(Icon::CompareBack),
            "Back",
            true,
            compare(CompareMsg::Back),
        ))
        .child(spacer("compare-spacer-right"))
        .child(button(
            "compare-next",
            Some(Icon::CompareNext),
            "Next Group",
            state.group + 1 < groups,
            compare(CompareMsg::Group(true)),
        ))
}

/// A framed panel `width` by `height` at `left` with a picture fitted in it.
fn pane(
    key: &str,
    frame: &'static str,
    (left, width, height, top): (f32, f32, f32, f32),
    shown: &Picture,
) -> Element<Msg> {
    let (x, y, fit_width, fit_height) = contain(
        width - 2.0 * PANE_FRAME_WIDTH,
        height - 2.0 * PANE_FRAME_WIDTH,
        shown.size,
    );
    Element::container(key.to_owned())
        .layout(LayoutStyle {
            overflow_x: Overflow::Clip,
            overflow_y: Overflow::Clip,
            ..placed(left, top, width, height)
        })
        .style(style(Some(tokens::COMPARE_PANEL), Some(frame), Some(radius::SM)).border_width(PANE_FRAME_WIDTH))
        .child(picture(
            format!("{key}-picture"),
            shown.source.as_deref(),
            (x + PANE_FRAME_WIDTH, y + PANE_FRAME_WIDTH, fit_width, fit_height),
        ))
}

fn stage(cx: &ViewCx, state: CompareState, (left, right): (&Picture, &Picture), diff: Option<&Diff>) -> Element<Msg> {
    let size = cx
        .viewport(STAGE)
        .map_or((800.0, 320.0), |size| (size.width, size.height));
    let (width, height) = size;
    let mut children = Vec::new();
    match state.view {
        View::SideBySide => {
            let half = (width - 1.0) / 2.0;
            let pane_width = half - PANE_PADDING - PANE_SEAM;
            let pane_height = height - 2.0 * PANE_PADDING;
            for (index, (key, frame, at, shown)) in [
                ("compare-left", tokens::COMPARE_LEFT, PANE_PADDING, left),
                ("compare-right", tokens::COMPARE_RIGHT, half + 1.0 + PANE_SEAM, right),
            ]
            .into_iter()
            .enumerate()
            {
                children.push(pane(key, frame, (at, pane_width, pane_height, PANE_PADDING), shown));
                let which = if index == 0 { state.left } else { state.right };
                // The toggle sits at the inner corner of each pane, beside the seam.
                let button_x = if index == 0 {
                    at + pane_width - CORNER_BUTTON_WIDTH - CORNER_INSET
                } else {
                    at + CORNER_INSET
                };
                let button_y = PANE_PADDING + pane_height - CORNER_BUTTON_HEIGHT - CORNER_INSET;
                children.push(
                    checked_button(
                        &format!("{key}-checkbox"),
                        Some(if shown.values.checked {
                            Icon::Check
                        } else {
                            Icon::Square
                        }),
                        "",
                        shown.values.checked,
                        compare(CompareMsg::Check(which)),
                    )
                    .named(format!("Check {}", shown.name))
                    .layout(LayoutStyle {
                        align_items: Align::Center,
                        justify: Justify::Center,
                        ..placed(button_x, button_y, CORNER_BUTTON_WIDTH, CORNER_BUTTON_HEIGHT)
                    }),
                );
            }
        }
        View::Diff => {
            let panel = Element::container("compare-diff-panel")
                .layout(placed(0.0, 0.0, width, height))
                .style(style(Some(DIFF_BACKGROUND), None, Some(radius::SM)));
            children.push(match diff {
                Some(diff) => {
                    let (x, y, fit_width, fit_height) = contain(width, height, diff.size);
                    panel.child(picture(
                        "compare-diff-picture".to_owned(),
                        Some(&diff.source),
                        (x, y, fit_width, fit_height),
                    ))
                }
                None => panel.child(
                    Element::container("compare-diff-computing")
                        .layout(placed(0.0, height / 2.0 - 10.0, width, 20.0))
                        .child(text(
                            "compare-diff-computing-text",
                            crate::widgets::i18n::fl(
                                "compare_computing_diff_text",
                                &[],
                                "Computing diff...".to_owned(),
                            ),
                            typography::BODY,
                            color::ON_SURFACE_MUTED,
                        )),
                ),
            });
        }
        View::Split => {
            let split = (width * state.split).round();
            for (key, frame, from, to, shown) in [
                ("compare-split-left", tokens::COMPARE_LEFT, 0.0, split, left),
                ("compare-split-right", tokens::COMPARE_RIGHT, split, width, right),
            ] {
                children.push(
                    Element::container(key.to_owned())
                        .layout(LayoutStyle {
                            overflow_x: Overflow::Clip,
                            overflow_y: Overflow::Clip,
                            ..placed(from, 0.0, to - from, height)
                        })
                        .style(style(Some(tokens::COMPARE_PANEL), Some(frame), None))
                        .child(picture(format!("{key}-picture"), shown.source.as_deref(), {
                            let fit = fitted(width, height, shown.size);
                            (fit.0 - from, fit.1, fit.2, fit.3)
                        })),
                );
            }
            children.push(
                Element::container("compare-split-line")
                    .layout(placed(split - 1.0, 0.0, 2.0, height))
                    .style(style(Some(tokens::COMPARE_SPLIT), None, None)),
            );
        }
        View::Overlay => {
            children.push(
                Element::container("compare-overlay-panel")
                    .layout(placed(0.0, 0.0, width, height))
                    .style(style(Some(tokens::COMPARE_PANEL), None, Some(radius::SM)))
                    .child(picture(
                        "compare-overlay-left".to_owned(),
                        left.source.as_deref(),
                        fitted(width, height, left.size),
                    ))
                    .child(
                        picture(
                            "compare-overlay-right".to_owned(),
                            right.source.as_deref(),
                            fitted(width, height, right.size),
                        )
                        .style(Style {
                            effects: Effects {
                                opacity: Some((state.alpha * 100.0).round() as u8),
                                ..Effects::default()
                            }
                            .into(),
                            ..Style::default()
                        }),
                    ),
            );
        }
    }
    // A scrolling node, so the view learns its size and fits the pictures to it; nothing in it ever scrolls.
    Element::container(STAGE)
        .layout(LayoutStyle {
            grow: 1.0,
            basis: Dimension::Px(0.0),
            overflow_x: Overflow::Clip,
            overflow_y: Overflow::Scroll,
            ..LayoutStyle::default()
        })
        .with_children(children)
}

fn info(cx: &ViewCx, left: &Picture, right: &Picture) -> Element<Msg> {
    let columns = Tool::SimilarImages.columns();
    let at = |wanted: Column| columns.iter().position(|(column, _)| *column == wanted).unwrap_or(0);
    let rows = [
        ("File name", at(Column::FileName)),
        ("Path", at(Column::Path)),
        ("Size", at(Column::Size)),
        ("Resolution", at(Column::Dimensions)),
        ("Modification date", at(Column::ModificationDate)),
    ];
    let label_width = rows
        .iter()
        .map(|(label, _)| {
            cx.caret_offsets(&tr(label), tokens::SMALL)
                .and_then(|offsets| offsets.last().copied())
                .unwrap_or(0.0)
        })
        .fold(0.0, f32::max)
        + INFO_LABEL_PADDING;
    let cell = |key: String, content: String, color: &'static str, justify: Justify| {
        Element::container(format!("{key}-box"))
            .layout(LayoutStyle {
                size: Size {
                    width: Dimension::Auto,
                    height: Dimension::Px(INFO_ROW_HEIGHT),
                },
                align_items: Align::Center,
                justify,
                overflow_x: Overflow::Clip,
                shrink: 0.0,
                ..LayoutStyle::default()
            })
            .child(text_line(key, content, tokens::SMALL, color))
    };
    let column = |key: &str, width: Option<f32>, cells: Vec<Element<Msg>>| {
        Element::container(format!("compare-info-{key}"))
            .layout(LayoutStyle {
                direction: FlexDirection::Column,
                gap: INFO_ROW_GAP,
                grow: if width.is_some() { 0.0 } else { 1.0 },
                basis: Dimension::Px(width.unwrap_or(0.0)),
                shrink: 0.0,
                padding: match key {
                    "left" => Edges {
                        right: INFO_VALUE_PADDING,
                        ..Edges::all(0.0)
                    },
                    "right" => Edges {
                        left: INFO_VALUE_PADDING,
                        ..Edges::all(0.0)
                    },
                    _ => Edges::symmetric(0.0, INFO_LABEL_PADDING / 2.0),
                },
                overflow_x: Overflow::Clip,
                ..LayoutStyle::default()
            })
            .with_children(cells)
    };
    let divider = |key: &str| {
        Element::container(format!("compare-info-divider-{key}"))
            .layout(LayoutStyle {
                size: Size {
                    width: Dimension::Px(1.0),
                    height: Dimension::Auto,
                },
                shrink: 0.0,
                ..LayoutStyle::default()
            })
            .style(style(Some(tokens::DIALOG_BORDER), None, None))
    };
    let values = |side: &str, picture: &Picture, color: &'static str, justify: Justify| {
        rows.iter()
            .enumerate()
            .map(|(index, (_, column))| {
                cell(
                    format!("compare-info-{index}-{side}"),
                    picture.values.value(*column).into_owned(),
                    color,
                    justify,
                )
            })
            .collect::<Vec<_>>()
    };
    let labels = rows
        .iter()
        .enumerate()
        .map(|(index, (label, _))| {
            cell(
                format!("compare-info-{index}-label"),
                (*label).to_owned(),
                tokens::HINT,
                Justify::Center,
            )
        })
        .collect::<Vec<_>>();
    Element::container("compare-info-bar")
        .layout(LayoutStyle {
            padding: Edges {
                top: INFO_PADDING + 1.0,
                ..Edges::all(INFO_PADDING)
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(
            Some(tokens::COMPARE_INFO),
            Some(tokens::DIALOG_BORDER),
            Some(radius::SM),
        ))
        .child(column(
            "left",
            None,
            values("left", left, tokens::COMPARE_LEFT, Justify::End),
        ))
        .child(divider("left"))
        .child(column("label", Some(label_width), labels))
        .child(divider("right"))
        .child(column(
            "right",
            None,
            values("right", right, tokens::COMPARE_RIGHT, Justify::Start),
        ))
}

fn thumbnail(cx: &ViewCx, state: CompareState, index: usize, shown: &Picture) -> Element<Msg> {
    let key = format!("compare-thumb-{index}");
    let frame = if index == state.left {
        Some(tokens::COMPARE_LEFT)
    } else if index == state.right {
        Some(tokens::COMPARE_RIGHT)
    } else {
        None
    };
    let (x, y, width, height) = contain(
        THUMB_WIDTH - 2.0 * FRAME_WIDTH,
        THUMB_HEIGHT - 2.0 * FRAME_WIDTH,
        shown.size,
    );
    let side = |which: &str, icon: Icon, tip: &str, on: bool, enabled: bool, msg: CompareMsg| {
        let button_key = format!("{key}-{which}");
        let element = if on {
            let chosen = checked_button(&button_key, Some(icon), "", true, compare(msg));
            if which == "left" {
                chosen
            } else {
                chosen.style(style(
                    Some(tokens::COMPARE_RIGHT_BUTTON),
                    Some(tokens::COMPARE_RIGHT_BUTTON),
                    Some(radius::SM),
                ))
            }
        } else {
            button(&button_key, Some(icon), "", enabled, compare(msg))
        };
        let element = element.layout(LayoutStyle {
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(26.0),
            },
            align_items: Align::Center,
            justify: Justify::Center,
            ..LayoutStyle::default()
        });
        with_tooltip(cx, &button_key, element, tr(tip)).layout(LayoutStyle {
            direction: FlexDirection::Column,
            grow: 1.0,
            basis: Dimension::Px(0.0),
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(26.0),
            },
            ..LayoutStyle::default()
        })
    };
    Element::container(key.clone())
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            gap: 2.0,
            size: Size {
                width: Dimension::Px(THUMB_WIDTH),
                height: Dimension::Auto,
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(
            Element::container(format!("{key}-box"))
                .layout(LayoutStyle {
                    size: fixed(THUMB_WIDTH, THUMB_HEIGHT),
                    shrink: 0.0,
                    ..LayoutStyle::default()
                })
                .style(style(Some(tokens::COMPARE_THUMBNAIL), frame, Some(radius::SM)).border_width(FRAME_WIDTH))
                .child(picture(
                    format!("{key}-picture"),
                    shown.thumbnail.as_ref().or(shown.source.as_ref()).map(String::as_str),
                    (x + FRAME_WIDTH, y + FRAME_WIDTH, width, height),
                )),
        )
        .child(
            Element::container(format!("{key}-buttons"))
                .layout(LayoutStyle {
                    gap: 2.0,
                    align_items: Align::Center,
                    shrink: 0.0,
                    ..LayoutStyle::default()
                })
                .child(side(
                    "left",
                    Icon::ArrowLeft,
                    TIP_SET_LEFT,
                    index == state.left,
                    index != state.right,
                    CompareMsg::Left(index),
                ))
                .child(with_tooltip(
                    cx,
                    &format!("{key}-check"),
                    checked_button(
                        &format!("{key}-check"),
                        Some(if shown.values.checked {
                            Icon::Check
                        } else {
                            Icon::Square
                        }),
                        "",
                        shown.values.checked,
                        compare(CompareMsg::Check(index)),
                    )
                    .layout(LayoutStyle {
                        size: Size {
                            width: Dimension::Px(CHECK_BUTTON_WIDTH),
                            height: Dimension::Px(26.0),
                        },
                        align_items: Align::Center,
                        justify: Justify::Center,
                        ..LayoutStyle::default()
                    }),
                    tr(TIP_TOGGLE),
                ))
                .child(side(
                    "right",
                    Icon::ArrowRight,
                    TIP_SET_RIGHT,
                    index == state.right,
                    index != state.left,
                    CompareMsg::Right(index),
                )),
        )
        .child(
            Element::container(format!("{key}-name-box"))
                .layout(LayoutStyle {
                    size: fixed(THUMB_WIDTH, NAME_HEIGHT),
                    align_items: Align::Center,
                    justify: Justify::Center,
                    shrink: 0.0,
                    ..LayoutStyle::default()
                })
                .child(text(
                    format!("{key}-name"),
                    elide(cx, &shown.name, THUMB_WIDTH, tokens::SMALL),
                    tokens::SMALL,
                    color::ON_SURFACE,
                )),
        )
}

pub fn view(app: &Krokiet, cx: &ViewCx, state: CompareState) -> Element<Msg> {
    let rows = app.rows();
    let all = groups(rows);
    let shown = pictures(app, all.get(state.group).cloned().unwrap_or_default());
    if app.compare_images.loading() {
        return loading(app);
    }
    let mut page = Element::container("compare-screen")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            gap: 5.0,
            padding: Edges::all(5.0),
            grow: 1.0,
            ..LayoutStyle::default()
        })
        .style(style(Some(tokens::COMPARE_BACKGROUND), None, None))
        .child(toolbar(state, all.len()));
    let (Some(left), Some(right)) = (shown.get(state.left), shown.get(state.right)) else {
        return page;
    };
    let dimensions = Tool::SimilarImages
        .columns()
        .iter()
        .position(|(column, _)| *column == Column::Dimensions)
        .unwrap_or(2);
    if state.view == View::Diff && left.values.value(dimensions) != right.values.value(dimensions) {
        page = page.child(
            Element::container("compare-mismatch")
                .layout(LayoutStyle {
                    justify: Justify::Center,
                    align_items: Align::Center,
                    size: Size {
                        width: Dimension::Auto,
                        height: Dimension::Px(22.0),
                    },
                    shrink: 0.0,
                    ..LayoutStyle::default()
                })
                .style(style(Some(tokens::COMPARE_MISMATCH), None, Some(radius::SM)))
                .child(text(
                    "compare-mismatch-text",
                    "Different resolutions - diff results may be inaccurate",
                    tokens::SMALL,
                    tokens::COMPARE_RIGHT,
                )),
        );
    }
    let diff = app.diff_shown(left, right);
    page = page.child(stage(cx, state, (left, right), diff.as_ref()));
    let slider_row = |key: &str, value: f32, msg: fn(f32) -> CompareMsg| {
        Element::container(key.to_owned())
            .layout(LayoutStyle {
                padding: Edges::symmetric(0.0, 4.0),
                shrink: 0.0,
                ..LayoutStyle::default()
            })
            .child(slider(&format!("{key}-slider"), key, value, (0.0, 1.0), move |value| {
                compare(msg(value))
            }))
    };
    match state.view {
        View::Split => page = page.child(slider_row("compare-split-position", state.split, CompareMsg::Split)),
        View::Overlay => page = page.child(slider_row("compare-overlay-alpha", state.alpha, CompareMsg::Alpha)),
        View::SideBySide | View::Diff => {}
    }
    if state.info && state.view != View::Diff {
        page = page.child(info(cx, left, right));
    }
    page.child(
        Element::container("compare-thumbnails")
            .layout(LayoutStyle {
                gap: 5.0,
                padding: Edges::all(2.0),
                size: Size {
                    width: Dimension::Auto,
                    height: Dimension::Px(155.0),
                },
                overflow_x: Overflow::Scroll,
                shrink: 0.0,
                ..LayoutStyle::default()
            })
            .with_children(
                shown
                    .iter()
                    .enumerate()
                    .map(|(index, picture)| thumbnail(cx, state, index, picture)),
            ),
    )
}

/// Krokiet's overlay while the pictures of the group are decoded: a card with the count and Cancel.
fn loading(app: &Krokiet) -> Element<Msg> {
    let fl = crate::widgets::i18n::fl;
    let line = |key: &str, content: String, color: &'static str| {
        Element::container(format!("{key}-box"))
            .layout(LayoutStyle {
                justify: Justify::Center,
                shrink: 0.0,
                ..LayoutStyle::default()
            })
            .child(text(key.to_owned(), content, typography::BODY, color))
    };
    let card = Element::container("compare-loading-card")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            gap: 10.0,
            padding: Edges::all(24.0),
            align_items: Align::Center,
            justify: Justify::Center,
            size: fixed(LOADING_WIDTH, LOADING_HEIGHT),
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(
            Some(tokens::COMPARE_INFO),
            Some(tokens::DIALOG_BORDER),
            Some(radius::SM),
        ))
        .child(line(
            "compare-loading-title",
            fl("compare_loading_title_text", &[], "Please wait...".to_owned()),
            color::ON_SURFACE,
        ))
        .child(line(
            "compare-loading-images",
            fl("compare_loading_images_text", &[], "Loading images...".to_owned()),
            color::ON_SURFACE_MUTED,
        ))
        .child(line(
            "compare-loading-count",
            format!("{} / {}", app.compare_images.done, app.compare_images.total),
            color::ON_SURFACE_MUTED,
        ))
        .child(button(
            "compare-loading-cancel",
            None,
            &fl("compare_cancel_text", &[], "Cancel".to_owned()),
            true,
            compare(CompareMsg::Back),
        ));
    Element::container("compare-screen")
        .layout(LayoutStyle {
            align_items: Align::Center,
            justify: Justify::Center,
            grow: 1.0,
            ..LayoutStyle::default()
        })
        .style(style(Some(tokens::COMPARE_BACKGROUND), None, None))
        .child(card)
}
