//! The Info tab of the settings, full-width rows on the surface color.

use zelazo::{
    app::Element,
    ir::{Align, Dimension, Edges, FlexDirection, Justify, LayoutStyle, Size, Style, Token, tokens::color},
    svg::SvgSource,
};

use crate::{
    Cedinia, Clear, Link, Msg,
    access::AccessTest,
    i18n::{ids, tr},
    keys,
    look::{self, category_label, divider, fonts, line, tokens},
};

const LOGO_ROW: f32 = 140.0;
const LOGO_SIZE: f32 = 120.0;
const LINKS_ROW: f32 = 56.0;
const PERMISSION_ROW: f32 = 72.0;
const CACHE_ROW: f32 = 56.0;
const BUTTON_ROW: f32 = 56.0;
const BUTTON_HEIGHT: f32 = 40.0;
const LICENSE_BUTTON_HEIGHT: f32 = 44.0;
const LARGE_BUTTON_HEIGHT: f32 = 44.0;
const ROW_PADDING: f32 = 16.0;
const BUTTON_GAP: f32 = 8.0;
const TEXT_GAP: f32 = 2.0;
const NAME_PADDING: f32 = 12.0;
const NAME_GAP: f32 = 4.0;
const LICENSE_NAME: &str = "MIT";
const APP_NAME: &str = "Cedinia";

fn surface_row(key: &str, height: Option<f32>, direction: FlexDirection, padding: Edges<f32>) -> Element<Msg> {
    surface_block(key, height, direction, padding, BUTTON_GAP, Justify::Start)
}

fn surface_block(
    key: &str,
    height: Option<f32>,
    direction: FlexDirection,
    padding: Edges<f32>,
    gap: f32,
    justify: Justify,
) -> Element<Msg> {
    Element::container(key.to_owned())
        .layout(LayoutStyle {
            direction,
            align_items: Align::Center,
            justify,
            gap,
            padding,
            size: Size {
                width: Dimension::Auto,
                height: height.map_or(Dimension::Auto, Dimension::Px),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(color::SURFACE)),
            ..Style::default()
        })
}

fn text_column(key: &str, gap: f32, align: Align) -> Element<Msg> {
    Element::container(key.to_owned()).layout(LayoutStyle {
        direction: FlexDirection::Column,
        align_items: align,
        justify: Justify::Center,
        gap,
        grow: 1.0,
        min_size: Size {
            width: Dimension::Px(0.0),
            height: Dimension::Auto,
        },
        ..LayoutStyle::default()
    })
}

fn side_padding() -> Edges<f32> {
    Edges::symmetric(0.0, ROW_PADDING)
}

fn about(app: &Cedinia) -> Vec<Element<Msg>> {
    let logo = Element::image(
        keys::INFO_LOGO,
        SvgSource::new("nav_logo", LOGO_SIZE as u32, LOGO_SIZE as u32)
            .colors()
            .to_string(),
    )
    .layout(LayoutStyle {
        size: Size {
            width: Dimension::Px(LOGO_SIZE),
            height: Dimension::Px(LOGO_SIZE),
        },
        shrink: 0.0,
        ..LayoutStyle::default()
    });
    let mut logo_row = surface_row(keys::INFO_LOGO_ROW, Some(LOGO_ROW), FlexDirection::Row, Edges::all(0.0));
    logo_row = logo_row.child(Element::container("info-logo-left").layout(LayoutStyle {
        grow: 1.0,
        ..LayoutStyle::default()
    }));
    logo_row = logo_row
        .child(logo)
        .child(Element::container("info-logo-right").layout(LayoutStyle {
            grow: 1.0,
            ..LayoutStyle::default()
        }));
    let name = format!("{APP_NAME} {}", crate::VERSION);
    let title = surface_block(
        keys::INFO_NAME_ROW,
        None,
        FlexDirection::Column,
        Edges::symmetric(NAME_PADDING, ROW_PADDING),
        NAME_GAP,
        Justify::Center,
    )
    .child(look::paragraph(
        keys::INFO_NAME,
        &name,
        fonts::TITLE_LG_BOLD,
        color::ON_SURFACE,
    ))
    .child(look::paragraph(
        keys::INFO_ABOUT,
        &tr(ids::APP_SUBTITLE),
        fonts::BODY_LG,
        color::ON_SURFACE_MUTED,
    ))
    .child(look::paragraph(
        keys::INFO_LICENSE,
        &tr(ids::APP_LICENSE),
        fonts::CAPTION,
        tokens::TEXT_DISABLED,
    ));
    let mut links = surface_row(
        keys::INFO_LINKS,
        Some(LINKS_ROW),
        FlexDirection::Row,
        Edges::symmetric(BUTTON_GAP, 12.0),
    );
    for link in Link::ALL {
        links = links.child(look::sized_button(
            &keys::link(link),
            &link.label(),
            tokens::ACCENT_MUTED,
            tokens::ACCENT_LIGHT,
            BUTTON_HEIGHT,
            true,
            Msg::OpenUrl(link),
        ));
    }
    let mut rows = vec![
        category_label(keys::INFO_ABOUT_LABEL, &tr(ids::ABOUT_APP_LABEL)),
        logo_row,
        title,
        links,
    ];
    if let Some(error) = &app.notice {
        rows.push(
            surface_block(
                keys::INFO_NOTICE,
                None,
                FlexDirection::Column,
                Edges::symmetric(NAME_GAP, ROW_PADDING),
                NAME_GAP,
                Justify::Center,
            )
            .child(look::paragraph(
                "info-notice-text",
                error,
                fonts::CAPTION,
                color::DANGER,
            )),
        );
    }
    rows.push(divider("info-about-divider"));
    rows
}

fn permission(app: &Cedinia) -> Element<Msg> {
    let granted = app.files_access != Some(false);
    let (status, tint) = if granted {
        (tr(ids::GRANT), color::SUCCESS)
    } else {
        (tr(ids::NO_PERMISSION_SCAN_WARNING), color::DANGER)
    };
    let texts = text_column("info-permission-text", TEXT_GAP, Align::Start)
        .child(
            surface_row("info-permission-title", None, FlexDirection::Row, Edges::all(0.0))
                .style(Style::default())
                .child(look::icon(
                    "info-permission-icon",
                    look::Icon::Lock,
                    16.0,
                    color::ON_SURFACE,
                ))
                .child(line(
                    "info-permission-name".to_owned(),
                    tr(ids::PERMISSION_TITLE),
                    fonts::LABEL_LG,
                    color::ON_SURFACE,
                )),
        )
        .child(line("info-permission-status".to_owned(), status, fonts::BODY, tint));
    let mut row = surface_row(
        keys::INFO_PERMISSION,
        Some(PERMISSION_ROW),
        FlexDirection::Row,
        side_padding(),
    )
    .child(texts);
    if !granted {
        row = row.child(look::sized_button(
            keys::INFO_PERMISSION_GRANT,
            &tr(ids::GRANT),
            color::WARNING,
            color::ON_ACCENT,
            LARGE_BUTTON_HEIGHT,
            false,
            Msg::RequestFilesAccess,
        ));
    }
    row
}

fn access_result(app: &Cedinia) -> String {
    match app.access_test {
        AccessTest::Idle | AccessTest::Running | AccessTest::Done(_) => String::new(),
        AccessTest::Stopped => tr(ids::COLLECT_TEST_CANCELLED),
    }
}

fn collect_test(app: &Cedinia) -> Vec<Element<Msg>> {
    let running = app.access_test == AccessTest::Running;
    let (key, label, fill, msg) = if running {
        (
            keys::ACCESS_STOP,
            tr(ids::DIAGNOSTICS_COLLECT_TEST_STOP),
            color::WARNING,
            Msg::StopAccessTest,
        )
    } else {
        (
            keys::ACCESS_RUN,
            tr(ids::DIAGNOSTICS_COLLECT_TEST_RUN),
            color::ACCENT,
            Msg::RunAccessTest,
        )
    };
    let texts = text_column(keys::ACCESS_HEADER, TEXT_GAP, Align::Start)
        .child(line(
            format!("{}-title", keys::ACCESS_HEADER),
            tr(ids::DIAGNOSTICS_COLLECT_TEST),
            fonts::LABEL_LG,
            color::ON_SURFACE,
        ))
        .child(line(
            format!("{}-desc", keys::ACCESS_HEADER),
            tr(ids::DIAGNOSTICS_COLLECT_TEST_DESC),
            fonts::BODY,
            color::ON_SURFACE_MUTED,
        ))
        .child(line(
            keys::ACCESS_RESULT.to_owned(),
            access_result(app),
            fonts::CAPTION,
            color::WARNING,
        ));
    let row = surface_row(
        keys::ACCESS_BOX,
        None,
        FlexDirection::Row,
        Edges::symmetric(10.0, ROW_PADDING),
    )
    .child(texts)
    .child(look::sized_button(
        key,
        &label,
        fill,
        color::ON_ACCENT,
        LARGE_BUTTON_HEIGHT,
        false,
        msg,
    ));
    vec![row, divider("info-access-divider")]
}

fn cache(app: &Cedinia) -> Vec<Element<Msg>> {
    let format =
        |bytes: Option<u64>| bytes.map_or_else(String::new, |bytes| humansize::format_size(bytes, humansize::BINARY));
    let size = format(app.cache_bytes);
    let sizes = text_column("info-cache-text", TEXT_GAP, Align::Start)
        .child(line(
            "info-cache-thumbnails".to_owned(),
            format!("{}: {}", tr(ids::DIAGNOSTICS_THUMBNAILS), format(app.thumbnail_bytes)),
            fonts::SUBTITLE,
            color::ON_SURFACE,
        ))
        .child(line(
            keys::CACHE_SIZE.to_owned(),
            format!("{}: {size}", tr(ids::DIAGNOSTICS_APP_CACHE)),
            fonts::BODY,
            color::ON_SURFACE_MUTED,
        ));
    let buttons = surface_row(
        keys::INFO_CACHE_BUTTONS,
        Some(BUTTON_ROW),
        FlexDirection::Row,
        Edges::symmetric(BUTTON_GAP, ROW_PADDING),
    )
    .child(look::sized_button(
        keys::THUMBNAILS_CLEAR,
        &tr(ids::DIAGNOSTICS_CLEAR_THUMBNAILS),
        tokens::DANGER_70,
        color::ON_DANGER,
        BUTTON_HEIGHT,
        true,
        Msg::AskClear(Clear::Thumbnails),
    ))
    .child(look::sized_button(
        keys::CACHE_CLEAR,
        &tr(ids::DIAGNOSTICS_CLEAR_CACHE),
        tokens::DANGER_50,
        color::ON_DANGER,
        BUTTON_HEIGHT,
        true,
        Msg::AskClear(Clear::Cache),
    ));
    vec![
        category_label(keys::INFO_CACHE, &tr(ids::CACHE_LABEL)),
        surface_block(
            "info-cache-sizes",
            Some(CACHE_ROW),
            FlexDirection::Row,
            side_padding(),
            TEXT_GAP,
            Justify::Center,
        )
        .child(sizes),
        divider("info-cache-divider"),
        buttons,
    ]
}

fn logs(app: &Cedinia) -> Vec<Element<Msg>> {
    let (fill, tint) = if app.log_exporting {
        (color::SURFACE_VARIANT, tokens::TEXT_DISABLED)
    } else {
        (color::ACCENT, color::ON_ACCENT)
    };
    vec![
        category_label(keys::INFO_LOGS, &tr(ids::LOGS_LABEL)),
        surface_row(
            "info-logs-row",
            Some(BUTTON_ROW),
            FlexDirection::Row,
            Edges::symmetric(BUTTON_GAP, ROW_PADDING),
        )
        .child(look::sized_button(
            keys::LOGS_EXPORT,
            &tr(ids::DIAGNOSTICS_EXPORT_LOGS),
            fill,
            tint,
            BUTTON_HEIGHT,
            true,
            Msg::ExportLogs,
        )),
    ]
}

fn license() -> Vec<Element<Msg>> {
    let texts = text_column("info-license-text", TEXT_GAP, Align::Start)
        .child(line(
            "info-license-name".to_owned(),
            APP_NAME,
            fonts::SUBTITLE_SEMIBOLD,
            color::ON_SURFACE,
        ))
        .child(line(
            "info-license-kind".to_owned(),
            LICENSE_NAME,
            fonts::BODY_SEMIBOLD,
            color::SUCCESS,
        ));
    vec![
        category_label("info-license-label", &tr(ids::LICENSES_LABEL)),
        surface_row(
            "info-license-row",
            None,
            FlexDirection::Row,
            Edges::symmetric(10.0, ROW_PADDING),
        )
        .child(texts)
        .child(look::sized_button(
            keys::LICENSES_OPEN,
            &tr(ids::THIRD_PARTY_LICENSES),
            tokens::ACCENT_MUTED,
            tokens::ACCENT_LIGHT,
            LICENSE_BUTTON_HEIGHT,
            false,
            Msg::Licenses(true),
        )),
    ]
}

pub fn info(app: &Cedinia) -> Element<Msg> {
    let mut rows = about(app);
    rows.push(category_label(keys::INFO_DIAGNOSTICS, &tr(ids::DIAGNOSTICS_HEADER)));
    rows.push(permission(app));
    rows.push(divider("info-permission-divider"));
    rows.extend(collect_test(app));
    rows.extend(cache(app));
    rows.extend(logs(app));
    rows.extend(license());
    Element::container(keys::SETTINGS_INFO)
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            overflow_y: zelazo::ir::Overflow::ScrollHidden,
            grow: 1.0,
            basis: Dimension::Px(0.0),
            ..LayoutStyle::default()
        })
        .with_children(rows)
}
