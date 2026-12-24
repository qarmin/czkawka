//! The toolbar of Disk Usage (Treemap and Rings, view toggles, the file types in their colours, the zoom) and the
//! line under it with the folder shown.

use krokiet_zelazo_widgets::{
    controls::{accent_button, button, colored_icon, fixed, style, text},
    icons::Icon,
    table::elide,
    tokens,
};
use zelazo::{
    app::{Element, ViewCx},
    ir::{
        Align, Cursor, Dimension, FlexDirection, Justify, LayoutStyle, Role, Size,
        tokens::{color, radius, typography},
    },
};

use crate::{
    Msg,
    disk_detail::DiskView,
    disk_tree::Category,
    disk_usage::{DiskState, DiskToggle, DiskZoom, Mode},
};

/// Krokiet's `hint_color.with-alpha(0.45)`.
const INACTIVE_TOGGLE: &str = "color.hint/45";
const DIVIDER_HEIGHT: f32 = 20.0;
const TOOLBAR: f32 = 32.0;
const LOCATION_TEXT_MIN: f32 = 120.0;
const LOCATION_TEXT_RESERVE: f32 = 180.0;
/// Krokiet's location row sits about 2 px lower than the centre of its height.
const TYPE_BUTTON: f32 = 26.0;
const TYPE_ICON: f32 = 18.0;

const TIP_HEADERS: &str = "Folder headers with name and size";
const TIP_BORDERS: &str = "Nested borders";
const TIP_EXTENSIONS: &str = "File extensions";
const TIP_ZOOM_UP: &str = "Up one level";
const TIP_ZOOM_RESET: &str = "Back to the whole scan";

/// `element` with the hint `tip` (translated) under it, which still takes only the room of the element.
fn tipped(cx: &ViewCx, key: &str, element: Element<Msg>, tip: &str) -> Element<Msg> {
    zelazo::widgets::with_tooltip(cx, key, element, krokiet_zelazo_widgets::i18n::tr(tip)).layout(LayoutStyle {
        direction: FlexDirection::Column,
        shrink: 0.0,
        ..LayoutStyle::default()
    })
}

fn toggle_icon(key: &str, icon: Icon, active: bool, msg: Msg) -> Element<Msg> {
    Element::new(key.to_owned(), Role::Button)
        .named(icon.as_str())
        .layout(LayoutStyle {
            size: fixed(TYPE_BUTTON, TYPE_BUTTON),
            align_items: Align::Center,
            justify: Justify::Center,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(None, None, Some(radius::SM)))
        .cursor(Cursor::Pointer)
        .on_press(msg)
        .child(colored_icon(
            format!("{key}-icon"),
            icon,
            if active { color::ON_SURFACE } else { INACTIVE_TOGGLE },
            TYPE_ICON,
        ))
}

/// A view toggle: lit while on.
fn switch_icon(key: &str, icon: Icon, on: bool, toggle: DiskToggle) -> Element<Msg> {
    toggle_icon(key, icon, on, Msg::DiskToggle(toggle)).state(zelazo::ir::State {
        selected: on,
        ..zelazo::ir::State::default()
    })
}

pub(crate) fn toolbar(cx: &ViewCx, state: &DiskState, view: &DiskView) -> Element<Msg> {
    let mode = |key: &str, label: &str, target: Mode| {
        if state.mode == target {
            accent_button(key, label, Msg::DiskMode(target))
        } else {
            button(key, None, label, true, Msg::DiskMode(target))
        }
    };
    let types = Category::TYPES.into_iter().map(|category| {
        let icon = category.icon();
        let enabled = !state.hidden_types.contains(&category);
        let key = format!("disk-type-{icon}");
        let button = Element::new(key.clone(), Role::Button)
            .named(icon.as_str())
            .layout(LayoutStyle {
                size: fixed(TYPE_BUTTON, TYPE_BUTTON),
                align_items: Align::Center,
                justify: Justify::Center,
                shrink: 0.0,
                ..LayoutStyle::default()
            })
            .style(style(None, None, Some(radius::SM)))
            .cursor(Cursor::Pointer)
            .on_pointer_down(move |press| Msg::DiskType(category, press.modifiers.ctrl))
            .child(colored_icon(
                format!("{key}-icon"),
                icon,
                if enabled {
                    category.color().to_hex()
                } else {
                    INACTIVE_TOGGLE.to_owned()
                },
                TYPE_ICON,
            ));
        tipped(cx, &key, button, category.name())
    });
    let mut bar = Element::container("disk-toolbar")
        .layout(LayoutStyle {
            gap: 12.0,
            align_items: Align::Center,
            wrap: true,
            min_size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(TOOLBAR),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(
            Element::container("disk-modes")
                .layout(LayoutStyle {
                    gap: 5.0,
                    align_items: Align::Center,
                    shrink: 0.0,
                    ..LayoutStyle::default()
                })
                .child(mode("disk-treemap", "Treemap", Mode::Treemap))
                .child(mode("disk-rings", "Rings", Mode::Rings)),
        )
        .child(
            Element::container("disk-switches")
                .layout(LayoutStyle {
                    gap: 2.0,
                    shrink: 0.0,
                    ..LayoutStyle::default()
                })
                .child(tipped(
                    cx,
                    "disk-headers",
                    switch_icon("disk-headers", Icon::FolderHeader, view.headers, DiskToggle::Headers),
                    TIP_HEADERS,
                ))
                .child(tipped(
                    cx,
                    "disk-borders",
                    switch_icon("disk-borders", Icon::Borders, view.borders, DiskToggle::Borders),
                    TIP_BORDERS,
                ))
                .child(tipped(
                    cx,
                    "disk-extensions",
                    switch_icon(
                        "disk-extensions",
                        Icon::Extensions,
                        state.extensions_open,
                        DiskToggle::Extensions,
                    ),
                    TIP_EXTENSIONS,
                )),
        )
        .child(divider("disk-divider-types"))
        .child(
            Element::container("disk-types")
                .layout(LayoutStyle {
                    gap: 2.0,
                    shrink: 0.0,
                    ..LayoutStyle::default()
                })
                .with_children(types),
        );
    if state.mode == Mode::Rings {
        bar = bar.child(
            Element::container("disk-levels")
                .layout(LayoutStyle {
                    gap: 8.0,
                    align_items: Align::Center,
                    shrink: 0.0,
                    ..LayoutStyle::default()
                })
                .child(text(
                    "disk-levels-label",
                    format!("Levels {}", view.levels),
                    typography::BODY,
                    color::ON_SURFACE,
                ))
                .child(
                    krokiet_zelazo_widgets::slider::slider(
                        "disk-levels-slider",
                        "Levels",
                        view.levels as f32,
                        (2.0, 8.0),
                        |levels| Msg::DiskLevels(levels.round() as usize),
                    )
                    .layout(LayoutStyle {
                        size: fixed(140.0, 30.0),
                        align_items: Align::Center,
                        shrink: 0.0,
                        ..LayoutStyle::default()
                    }),
                ),
        );
    }
    bar.child(divider("disk-divider-end")).child(location(cx, state))
}

/// The thin vertical line between the groups of the toolbar.
fn divider(key: &str) -> Element<Msg> {
    Element::container(key.to_owned())
        .layout(LayoutStyle {
            size: fixed(1.0, DIVIDER_HEIGHT),
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(Some(tokens::TOOLBAR_DIVIDER), None, None))
}

/// The end of the toolbar: zoom out, back to the whole scan, and the folder shown (elided to the room left).
fn location(cx: &ViewCx, state: &DiskState) -> Element<Msg> {
    let shown = state.zoom_text();
    let room = cx.viewport("disk-area").map_or(LOCATION_TEXT_MIN, |size| {
        (size.width - LOCATION_TEXT_RESERVE).max(LOCATION_TEXT_MIN)
    });
    let shown = elide(cx, &shown, room, typography::BODY);
    let can_zoom_out = !state.zoom.is_empty();

    Element::container("disk-location")
        .layout(LayoutStyle {
            gap: 2.0,
            align_items: Align::Center,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(tipped(
            cx,
            "disk-zoom-up",
            toggle_icon("disk-zoom-up", Icon::ZoomUp, can_zoom_out, Msg::DiskZoom(DiskZoom::Up)),
            TIP_ZOOM_UP,
        ))
        .child(tipped(
            cx,
            "disk-zoom-reset",
            toggle_icon(
                "disk-zoom-reset",
                Icon::ZoomReset,
                can_zoom_out,
                Msg::DiskZoom(DiskZoom::Reset),
            ),
            TIP_ZOOM_RESET,
        ))
        .child(text("disk-zoom", shown, typography::BODY, color::ON_SURFACE))
}
