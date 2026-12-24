//! The about screen: the logo with the name, the version, the author, two lines of motto and six link buttons.

use krokiet_zelazo_widgets::{
    controls::{button, fixed, text},
    tokens,
};
use zelazo::{
    app::{Element, ViewCx},
    ir::{
        Align, Dimension, FlexDirection, Justify, LayoutStyle, Overflow, Size,
        tokens::{color, typography},
    },
};

use crate::{Msg, Popup, VERSION};

const OTHER_APPS: &str = "Other Apps";
const DIAGNOSTIC: &str = "Diagnostic Info";
const URL_PREFIX: &str = "http";

const LOGO: (f32, f32) = (385.0, 460.0);
const LOGO_BOX: &str = "about-logo-box";
/// The link buttons in their rows, with what each opens in the original; the mock only says it.
const LINKS: [[(&str, &str); 3]; 2] = [
    [
        ("Repository", "https://github.com/qarmin/czkawka"),
        (
            "Instruction",
            "https://github.com/qarmin/czkawka/blob/master/instructions/Instruction.md",
        ),
        ("Donation", "https://github.com/sponsors/qarmin"),
    ],
    [
        ("Translation", "https://crowdin.com/project/czkawka"),
        (OTHER_APPS, "the list of other apps"),
        (DIAGNOSTIC, "the build and diagnostic information"),
    ],
];

fn centered(key: &str, element: Element<Msg>) -> Element<Msg> {
    centered_below(key, 0.0, element)
}

/// Slint's lines are not all the same height, so each one has the room above it measured against Krokiet.
fn centered_below(key: &str, above: f32, element: Element<Msg>) -> Element<Msg> {
    Element::container(format!("{key}-row"))
        .layout(LayoutStyle {
            margin: zelazo::ir::Edges {
                top: above,
                ..zelazo::ir::Edges::all(0.0)
            },
            justify: Justify::Center,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(element)
}

/// The logo as large as Slint's `ImageFit.contain` makes it in the room the box gives it.
fn logo_size(cx: &ViewCx) -> (f32, f32) {
    let room = cx.viewport(LOGO_BOX).map_or(LOGO, |size| (size.width, size.height));
    let scale = (room.0 / LOGO.0).min(room.1 / LOGO.1);
    (LOGO.0 * scale, LOGO.1 * scale)
}

pub fn view(cx: &ViewCx) -> Element<Msg> {
    let logo_size = logo_size(cx);
    let logo = Element::container(LOGO_BOX)
        .layout(LayoutStyle {
            grow: 1.0,
            justify: Justify::Center,
            align_items: Align::Center,
            overflow_x: Overflow::Scroll,
            overflow_y: Overflow::Scroll,
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(0.0),
            },
            ..LayoutStyle::default()
        })
        .child(
            Element::image("about-logo", crate::pictures::LOGO_SOURCE).layout(LayoutStyle {
                size: fixed(logo_size.0, logo_size.1),
                shrink: 0.0,
                ..LayoutStyle::default()
            }),
        );
    let lines = Element::container("about-lines")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            padding: zelazo::ir::Edges {
                top: 3.0,
                right: 0.0,
                bottom: 9.0,
                left: 0.0,
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(centered(
            "about-author",
            text(
                "about-author",
                "2020 - 2026  Rafał Mikrut(qarmin)",
                tokens::HEADER,
                color::ON_SURFACE,
            ),
        ))
        .child(centered_below(
            "about-motto",
            13.0,
            text(
                "about-motto",
                "This program is free to use and will always be. See the MIT/GPL License for details.",
                typography::BODY,
                color::ON_SURFACE,
            ),
        ))
        .child(centered_below(
            "about-unicorn",
            11.0,
            text(
                "about-unicorn",
                "You may not look at a unicorn, but the unicorn always looks at you.",
                typography::BODY,
                color::ON_SURFACE,
            ),
        ));
    let rows = LINKS.iter().enumerate().map(|(row, labels)| {
        let buttons = labels.iter().map(|(label, target)| {
            let key = format!("about-{}", label.to_lowercase().replace(' ', "-"));
            let msg = if *label == OTHER_APPS {
                Msg::Open(Popup::OtherApps)
            } else if *label == DIAGNOSTIC {
                Msg::Diagnostic(crate::diagnostic::DiagnosticMsg::Open)
            } else if target.starts_with(URL_PREFIX) {
                Msg::OpenUrl((*label).to_owned(), (*target).to_owned())
            } else {
                Msg::Note(format!("{label}: would open {target} (mock: nothing is opened)"))
            };
            button(&key, None, label, true, msg).layout(LayoutStyle {
                grow: 1.0,
                basis: Dimension::Px(0.0),
                size: Size {
                    width: Dimension::Auto,
                    height: Dimension::Px(32.0),
                },
                align_items: Align::Center,
                justify: Justify::Center,
                ..LayoutStyle::default()
            })
        });
        Element::container(format!("about-links-{row}"))
            .layout(LayoutStyle {
                gap: 5.0,
                shrink: 0.0,
                ..LayoutStyle::default()
            })
            .with_children(buttons)
    });
    Element::container("about")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            grow: 1.0,
            padding: zelazo::ir::Edges {
                bottom: 2.0,
                ..zelazo::ir::Edges::all(0.0)
            },
            ..LayoutStyle::default()
        })
        .child(logo)
        .child(centered(
            "about-version",
            text("about-version", VERSION, tokens::HEADER, color::ON_SURFACE),
        ))
        .child(lines)
        .child(
            Element::container("about-links")
                .layout(LayoutStyle {
                    direction: FlexDirection::Column,
                    gap: 4.0,
                    shrink: 0.0,
                    ..LayoutStyle::default()
                })
                .with_children(rows),
        )
}
