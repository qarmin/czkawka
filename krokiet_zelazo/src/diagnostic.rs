//! The Diagnostic Info popup of the About page: the version line, whether ffmpeg and ffprobe can be started, a
//! refresh of those probes and a test that decodes a chosen picture, as in Krokiet.

use czkawka_core::common::{build_runtime_info::BuildRuntimeInfo, image::load_image_from_path};
use krokiet_zelazo_widgets::{
    controls::{std_button, style, text},
    tokens,
};
use zelazo::{
    app::{Element, Key, Task},
    ir::{
        Align, Dimension, Edges, FlexDirection, Justify, LayoutStyle, Overflow, Role, Size,
        tokens::{color, radius, typography},
    },
};

use crate::{DataSource, Krokiet, Msg, Popup, backend, confirm::scrim};

const SIZE: (f32, f32) = (640.0, 440.0);
const APP: &str = "Krokiet";
const LABEL_WIDTH: f32 = 80.0;
const RUNTIME_WIDTH: f32 = 70.0;
const MOCK_TEST: &str = "OK - sample.jpg - 800x600 Rgb8 - imagia";

/// What the probes found, with the text to copy into a bug report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Probe {
    pub ffmpeg: bool,
    pub ffprobe: bool,
    pub text: String,
}

impl Probe {
    fn mock() -> Self {
        Self {
            ffmpeg: true,
            ffprobe: true,
            text: format!("{APP} (mock)\n\nRuntime probes:\n  FFmpeg:    runtime=yes\n  FFprobe:   runtime=yes"),
        }
    }

    fn detect(refresh: bool) -> Self {
        if refresh {
            BuildRuntimeInfo::refresh_process_probes();
        } else if !BuildRuntimeInfo::get().probes_complete {
            BuildRuntimeInfo::detect_and_store();
        }
        let info = BuildRuntimeInfo::get();
        Self {
            ffmpeg: info.ffmpeg_runtime,
            ffprobe: info.ffprobe_runtime,
            text: info.format_diagnostic_text(APP),
        }
    }
}

#[derive(Debug, Default)]
pub struct Diagnostic {
    pub probe: Option<Probe>,
    pub refreshing: bool,
    pub testing: bool,
    /// The result of the last test and whether it decoded.
    pub test: Option<(String, bool)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiagnosticMsg {
    Open,
    Refresh,
    Probed(Probe),
    TestFile,
    Tested(Option<(String, bool)>),
}

fn test_file(path: &str) -> (String, bool) {
    let name = std::path::Path::new(path)
        .file_name()
        .map_or_default(|name| name.to_string_lossy().into_owned());
    match load_image_from_path(path, None) {
        Ok(loaded) => (
            format!(
                "OK - {name} - {}x{} {:?} - imagia",
                loaded.original_width,
                loaded.original_height,
                loaded.image.color()
            ),
            true,
        ),
        Err(error) => (format!("Error - {name} - {error} - decoder: imagia"), false),
    }
}

impl Krokiet {
    pub(crate) fn diagnostic_update(&mut self, msg: DiagnosticMsg) -> Task<Msg> {
        let real = self.source == DataSource::Real;
        match msg {
            DiagnosticMsg::Open => {
                self.popup = Some(Popup::Diagnostic);
                self.diagnostic = Diagnostic::default();
                if real {
                    return Task::run(|| Msg::Diagnostic(DiagnosticMsg::Probed(Probe::detect(false))));
                }
                self.diagnostic.probe = Some(Probe::mock());
            }
            DiagnosticMsg::Refresh => {
                if real && !self.diagnostic.refreshing {
                    self.diagnostic.refreshing = true;
                    return Task::run(|| Msg::Diagnostic(DiagnosticMsg::Probed(Probe::detect(true))));
                }
            }
            DiagnosticMsg::Probed(probe) => {
                self.diagnostic.probe = Some(probe);
                self.diagnostic.refreshing = false;
            }
            DiagnosticMsg::TestFile => {
                if self.diagnostic.testing {
                    return Task::none();
                }
                if !real {
                    self.diagnostic.test = Some((MOCK_TEST.to_owned(), true));
                    return Task::none();
                }
                self.diagnostic.testing = true;
                return Task::run(|| {
                    let chosen = backend::files::choose("Test File", false, false)
                        .ok()
                        .and_then(|mut chosen| chosen.pop());
                    Msg::Diagnostic(DiagnosticMsg::Tested(chosen.map(|path| test_file(&path))))
                });
            }
            DiagnosticMsg::Tested(result) => {
                self.diagnostic.testing = false;
                if result.is_some() {
                    self.diagnostic.test = result;
                }
            }
        }
        Task::none()
    }
}

fn feature_row(key: &str, label: &str, ok: bool) -> Element<Msg> {
    let cell = |suffix: &str, width: f32, content: Element<Msg>| {
        Element::container(format!("{key}-{suffix}"))
            .layout(LayoutStyle {
                size: Size {
                    width: Dimension::Px(width),
                    height: Dimension::Auto,
                },
                justify: if suffix == "label" {
                    Justify::Start
                } else {
                    Justify::Center
                },
                shrink: 0.0,
                ..LayoutStyle::default()
            })
            .child(content)
    };
    let (word, tone) = if ok {
        ("yes", tokens::FEATURE_OK)
    } else {
        ("no", tokens::FEATURE_FAIL)
    };
    Element::container(key.to_owned())
        .layout(LayoutStyle {
            gap: 8.0,
            justify: Justify::Center,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(cell(
            "label",
            LABEL_WIDTH,
            text(format!("{key}-name"), label, typography::BODY, color::ON_SURFACE),
        ))
        .child(cell(
            "runtime",
            RUNTIME_WIDTH,
            text(format!("{key}-value"), word, typography::BODY, tone),
        ))
}

pub fn view(state: &Diagnostic) -> Element<Msg> {
    let title = Element::container("diagnostic-title")
        .layout(LayoutStyle {
            align_items: Align::Center,
            justify: Justify::Center,
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(30.0),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(Some(tokens::DIALOG_TITLE), None, None))
        .child(text(
            "diagnostic-title-text",
            "Diagnostic Info",
            tokens::BOLD,
            color::ON_SURFACE,
        ))
        .child(crate::confirm::close_in_title("diagnostic-close"));
    let lines = state.probe.as_ref().map_or_else(Vec::new, |probe| {
        probe
            .text
            .lines()
            .enumerate()
            .map(|(index, line)| {
                text(
                    format!("diagnostic-line-{index}"),
                    line,
                    tokens::SMALL,
                    color::ON_SURFACE,
                )
            })
            .collect()
    });
    let report = Element::container("diagnostic-text")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            grow: 1.0,
            basis: Dimension::Px(0.0),
            padding: Edges::all(8.0),
            overflow_y: Overflow::Scroll,
            ..LayoutStyle::default()
        })
        .with_children(lines);
    let (ffmpeg, ffprobe) = state
        .probe
        .as_ref()
        .map_or((false, false), |probe| (probe.ffmpeg, probe.ffprobe));
    let mut features = Element::container("diagnostic-features").layout(LayoutStyle {
        direction: FlexDirection::Column,
        gap: 4.0,
        padding: Edges::all(6.0),
        shrink: 0.0,
        ..LayoutStyle::default()
    });
    features = features
        .child(
            Element::container("diagnostic-header")
                .layout(LayoutStyle {
                    gap: 8.0,
                    justify: Justify::Center,
                    shrink: 0.0,
                    ..LayoutStyle::default()
                })
                .child(Element::container("diagnostic-header-label").layout(LayoutStyle {
                    size: Size {
                        width: Dimension::Px(LABEL_WIDTH),
                        height: Dimension::Auto,
                    },
                    ..LayoutStyle::default()
                }))
                .child(
                    Element::container("diagnostic-header-runtime")
                        .layout(LayoutStyle {
                            size: Size {
                                width: Dimension::Auto,
                                height: Dimension::Auto,
                            },
                            min_size: Size {
                                width: Dimension::Px(RUNTIME_WIDTH),
                                height: Dimension::Auto,
                            },
                            justify: Justify::Center,
                            ..LayoutStyle::default()
                        })
                        .child(text("diagnostic-runtime", "Runtime", tokens::BOLD, color::ON_SURFACE)),
                ),
        )
        .child(feature_row("diagnostic-ffmpeg", "FFmpeg", ffmpeg))
        .child(feature_row("diagnostic-ffprobe", "FFprobe", ffprobe));
    if let Some((result, ok)) = &state.test {
        features = features.child(text(
            "diagnostic-test-result",
            result.clone(),
            tokens::SMALL,
            if *ok { tokens::FEATURE_OK } else { tokens::FEATURE_FAIL },
        ));
    }
    let footer = Element::container("diagnostic-footer")
        .layout(LayoutStyle {
            gap: 8.0,
            padding: Edges::all(8.0),
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(std_button(
            "diagnostic-refresh",
            "Refresh",
            Msg::Diagnostic(DiagnosticMsg::Refresh),
        ))
        .child(std_button(
            "diagnostic-test-file",
            "Test File",
            Msg::Diagnostic(DiagnosticMsg::TestFile),
        ))
        .child(std_button("diagnostic-ok", "OK", Msg::ClosePopup));
    let dialog = Element::new("dialog", Role::Dialog)
        .named("Diagnostic Info")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            size: Size {
                width: Dimension::Px(SIZE.0),
                height: Dimension::Px(SIZE.1),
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
        .child(report)
        .child(features)
        .child(footer)
        .child(crate::confirm::border_overlay("diagnostic"));
    scrim(dialog)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_is_not_a_picture_reports_an_error_with_its_name() {
        let (text, ok) = test_file("/nonexistent/folder/picture.png");
        assert!(!ok);
        assert!(text.starts_with("Error - picture.png - "), "{text}");
    }
}
