//! The two small dialogs of Krokiet that are not confirmations of file actions: the question before cleaning the
//! outdated cache, and the list of other applications by the author.

use krokiet_zelazo_widgets::{
    controls::{dialog_button, std_button, style, text},
    tokens,
};
use zelazo::{
    app::{Element, Key},
    ir::{
        Align, Dimension, Edges, FlexDirection, Justify, LayoutStyle, Overflow, Role, Size,
        tokens::{color, radius, typography},
    },
};

use crate::{
    Msg,
    confirm::{frame_plain, scrim},
};

const CLEAN_CACHE_SIZE: (f32, f32) = (500.0, 300.0);
const OTHER_APPS_SIZE: (f32, f32) = (520.0, 420.0);
const APP_PADDING: f32 = 11.0;
const APP_GAP: f32 = 8.0;
const LIST_PADDING: f32 = 12.0;
const CLEAN_CACHE_QUESTION: &str = "Are you sure you want to clean outdated cache entries? This will remove cache entries for files that no longer exist or have been modified.";
const OTHER_APPS_TITLE: &str = "Other applications by qarmin";
const OTHER_APPS_NOTE: &str = "All listed applications are free and open source.";

/// Name, address and description of each application.
const APPS: [(&str, &str, &str); 6] = [
    (
        "Szyszka",
        "https://github.com/qarmin/szyszka",
        "Fast and powerful file renamer.",
    ),
    (
        "Mykrut",
        "https://github.com/qarmin/mykrut",
        "Simple fast and opinionated Linux file manager.",
    ),
    (
        "Dcmki Viewer",
        "https://github.com/qarmin/dcmki_viewer",
        "Simple DICOM viewer.",
    ),
    (
        "Video Thumbnailer",
        "https://github.com/qarmin/video_thumbnailer",
        "Wrapper around the video thumbnail generator used in Czkawka.",
    ),
    (
        "Space Finder",
        "https://github.com/qarmin/space_finder",
        "Simple finder of the biggest files on your system.",
    ),
    (
        "System Info Collector",
        "https://github.com/qarmin/system-info-collector",
        "Collects RAM/CPU usage from the OS and shows it as graphs.",
    ),
];

pub fn clean_cache() -> Element<Msg> {
    let question = text(
        "clean-cache-question",
        CLEAN_CACHE_QUESTION,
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
    .layout(LayoutStyle {
        size: Size {
            width: Dimension::Percent(100.0),
            height: Dimension::Auto,
        },
        ..LayoutStyle::default()
    });
    frame_plain(
        "Clean Outdated Cache",
        (CLEAN_CACHE_SIZE.0, Some(CLEAN_CACHE_SIZE.1)),
        vec![question],
        Some(dialog_button("dialog-ok", None, "Clean", true, Msg::Confirm)),
    )
}

fn app_row(index: usize, (name, address, description): (&str, &str, &str)) -> Element<Msg> {
    let key = format!("other-app-{index}");
    let labels = Element::container(format!("{key}-labels"))
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            grow: 1.0,
            basis: Dimension::Px(0.0),
            gap: 3.0,
            ..LayoutStyle::default()
        })
        .child(text(format!("{key}-name"), name, tokens::BOLD, color::ON_SURFACE))
        .child(text(
            format!("{key}-description"),
            description,
            tokens::SMALL,
            color::ON_SURFACE,
        ));
    Element::container(key.clone())
        .layout(LayoutStyle {
            gap: APP_GAP,
            align_items: Align::Center,
            padding: Edges::symmetric(APP_PADDING - 1.0, APP_PADDING),
            size: Size {
                width: Dimension::Percent(100.0),
                height: Dimension::Auto,
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(None, Some(tokens::DIALOG_BORDER), Some(radius::SM)))
        .child(labels)
        .child(std_button(
            &format!("{key}-open"),
            "Open",
            Msg::Note(format!("{name}: would open {address} (mock: nothing is opened)")),
        ))
}

pub fn other_apps() -> Element<Msg> {
    let title = Element::container("other-apps-title-bar")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            align_items: Align::Center,
            gap: 3.0,
            padding: Edges {
                top: 7.0,
                bottom: 5.0,
                ..Edges::all(6.0)
            },
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Auto,
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(Some(tokens::DIALOG_TITLE), None, None))
        .child(text(
            "other-apps-title",
            OTHER_APPS_TITLE,
            typography::BODY,
            color::ON_SURFACE,
        ))
        .child(text(
            "other-apps-note",
            OTHER_APPS_NOTE,
            tokens::SMALL,
            color::ON_SURFACE,
        ));
    let list = Element::container("other-apps-list")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            gap: APP_GAP,
            grow: 1.0,
            basis: Dimension::Px(0.0),
            padding: Edges::all(LIST_PADDING),
            overflow_y: Overflow::Scroll,
            ..LayoutStyle::default()
        })
        .with_children(APPS.iter().enumerate().map(|(index, app)| app_row(index, *app)));
    let footer = Element::container("other-apps-footer")
        .layout(LayoutStyle {
            justify: Justify::End,
            align_items: Align::Center,
            padding: Edges::all(10.0),
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(std_button("dialog-cancel", "Cancel", Msg::ClosePopup));
    let dialog = Element::new("dialog", Role::Dialog)
        .named("Other Apps")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            size: Size {
                width: Dimension::Px(OTHER_APPS_SIZE.0),
                height: Dimension::Px(OTHER_APPS_SIZE.1),
            },
            overflow_x: Overflow::Clip,
            overflow_y: Overflow::Clip,
            ..LayoutStyle::default()
        })
        .style(
            style(Some(tokens::DIALOG_BODY), Some(tokens::DIALOG_BORDER), Some(radius::LG))
                .border_width(crate::confirm::DIALOG_BORDER_WIDTH),
        )
        .on_key(|key, _| (key == Key::Escape).then_some(Msg::ClosePopup))
        .child(title)
        .child(list)
        .child(footer)
        .child(crate::confirm::border_overlay("other-apps"));
    scrim(dialog)
}
