//! The picture beside the results of Duplicate Files and Similar Images: the file under the cursor, shown when the
//! matching Tools option is on, decoded within 1024 x 1024 like Krokiet's preview panel.

use czkawka_core::common::{
    image::{ImgResizeOptions, check_if_can_display_image, load_image_from_path},
    path_utils::text_to_path,
};
use krokiet_zelazo_widgets::tokens;
use zelazo::{
    app::{Element, Task, ViewCx},
    assets::Rgba8Image,
    ir::{Cursor, Dimension, FlexDirection, LayoutStyle, Overflow, Size, Style, Token},
};

use crate::{
    DataSource, Krokiet, Msg, Screen,
    compare_images::{Preview, store},
    compare_view::{contain, picture},
    data::{Column, Hidden, Tool},
    options::{Switch, TextField, ToolOption},
    pictures,
    preview_crop::CropFrame,
    selection,
};

const MAX_SIDE: u32 = 1024;
const PANEL: &str = "preview-panel";
const AREA: &str = "results-with-preview";
const SPLITTER: &str = "preview-splitter";
const SPLITTER_WIDTH: f32 = 10.0;
const DEFAULT_SHARE: f32 = 0.5;
const MIN_SHARE: f32 = 0.15;
const MAX_SHARE: f32 = 0.85;

fn asset_name(path: &str) -> String {
    format!("preview:{path}")
}

/// The picture of `path` in the store, `None` when it is not one the viewer can show.
pub fn load(path: &str, frame: Option<CropFrame>) -> Option<Preview> {
    if !check_if_can_display_image(path) || std::fs::metadata(text_to_path(path)).is_ok_and(|meta| meta.len() == 0) {
        return None;
    }
    let loaded = load_image_from_path(
        text_to_path(path),
        Some(ImgResizeOptions {
            max_width: MAX_SIDE,
            max_height: MAX_SIDE,
        }),
    )
    .ok()?;
    let (width, height) = (loaded.image.width(), loaded.image.height());
    let mut data = loaded.image.into_rgba8();
    if let Some(frame) = frame {
        crate::preview_crop::draw(&mut data, width, frame);
    }
    let image = Rgba8Image { width, height, data };
    Some(Preview {
        source: store().replace(&asset_name(path), image),
        size: (width, height),
        thumbnail: None,
    })
}

#[derive(Debug, Default)]
pub struct ImagePreview {
    /// The file the panel is for, loaded or still loading.
    path: Option<String>,
    /// The file `picture` is of: the previous one stays on screen until the next is decoded, so moving through the
    /// results does not hide and show the panel (and move the table) for every row.
    shown: Option<String>,
    pub picture: Option<Preview>,
    generation: u64,
    /// The share of the width the panel takes; `None` until the splitter is dragged.
    share: Option<f32>,
}

impl ImagePreview {
    fn share(&self) -> f32 {
        self.share.unwrap_or(DEFAULT_SHARE)
    }

    /// Moves the splitter by `dx` pixels in a view `width` wide (to the right the panel shrinks).
    pub fn drag_splitter(&mut self, dx: f32, width: f32) {
        if width > 0.0 {
            self.share = Some((self.share() - dx / width).clamp(MIN_SHARE, MAX_SHARE));
        }
    }

    /// Nothing is wanted any more: the panel goes away.
    fn forget(&mut self) {
        self.path = None;
        self.drop_shown();
        self.generation += 1;
    }

    fn drop_shown(&mut self) {
        if let Some(path) = self.shown.take() {
            store().remove(&asset_name(&path));
        }
        self.picture = None;
    }

    /// A new picture replaces the one shown, whose asset is freed.
    fn show(&mut self, path: &str, picture: Preview) {
        let previous = self.shown.replace(path.to_owned());
        if let Some(previous) = previous.filter(|previous| previous != path) {
            store().remove(&asset_name(&previous));
        }
        self.picture = Some(picture);
    }
}

impl Krokiet {
    /// The file the preview should show now: the row last clicked, when the tool and its option allow a preview.
    fn preview_wanted(&self) -> Option<String> {
        let Screen::Tool(tool) = self.screen else {
            return None;
        };
        let option = match tool {
            Tool::DuplicateFiles => ToolOption::DuplicatePreview,
            Tool::SimilarImages => ToolOption::ImagesPreview,
            Tool::SimilarVideos | Tool::VideoOptimizer => ToolOption::VideosPreview,
            _ => return None,
        };
        if !self.settings.is_on(Switch::Tools(option)) || self.compare_open() {
            return None;
        }
        let row = self.rows().get(self.nav.last?).filter(|row| !row.header)?;
        match self.source {
            DataSource::Real if matches!(tool, Tool::SimilarVideos | Tool::VideoOptimizer) => match row.hidden() {
                Hidden::Thumbnail(path) => Some(path.clone()),
                _ => None,
            },
            DataSource::Real => Some(selection::full_path(tool, row)),
            DataSource::Mock => (tool == Tool::SimilarImages).then(|| pictures::name(row)),
        }
    }

    /// Follows the row under the cursor: starts decoding its file when it changed.
    /// The frame of the crop that Video Optimizer would make, drawn over the thumbnail of the row under the cursor.
    fn crop_frame(&self) -> Option<CropFrame> {
        let Screen::Tool(Tool::VideoOptimizer) = self.screen else {
            return None;
        };
        let row = self.rows().get(self.nav.last?)?;
        let crop = row.crop()?;
        let dimensions = selection::value(row, selection::column(Tool::VideoOptimizer, Column::Dimensions));
        let video_width = dimensions.split('x').next()?.parse().ok()?;
        let tiles = if self.settings.is_on(Switch::Tools(ToolOption::GenerateGrid)) {
            self.settings.number(TextField::ThumbnailTiles).unwrap_or(1)
        } else {
            1
        };
        Some(CropFrame {
            rectangle: crop.rectangle,
            video_width,
            tiles,
        })
    }

    pub(crate) fn preview_sync(&mut self) -> Task<Msg> {
        let wanted = self.preview_wanted();
        if wanted == self.preview.path {
            return Task::none();
        }
        let Some(path) = wanted else {
            self.preview.forget();
            return Task::none();
        };
        self.preview.generation += 1;
        self.preview.path = Some(path.clone());
        if self.source == DataSource::Mock {
            self.preview.show(
                &path,
                Preview {
                    source: pictures::source(&path),
                    size: (pictures::WIDTH, pictures::HEIGHT),
                    thumbnail: None,
                },
            );
            return Task::none();
        }
        let generation = self.preview.generation;
        let frame = self.crop_frame();
        Task::run(move || {
            let picture = load(&path, frame);
            Msg::PreviewLoaded(generation, path, picture)
        })
    }

    pub(crate) fn preview_loaded(&mut self, generation: u64, path: &str, picture: Option<Preview>) {
        if generation == self.preview.generation && self.preview.path.as_deref() == Some(path) {
            match picture {
                Some(picture) => self.preview.show(path, picture),
                None => self.preview.drop_shown(),
            }
        } else if picture.is_some() && self.preview.shown.as_deref() != Some(path) {
            store().remove(&asset_name(path));
        }
    }

    /// The results table, with the preview panel taking half of the width when a picture is shown.
    pub(crate) fn with_preview(&self, cx: &ViewCx, table: Element<Msg>) -> Element<Msg> {
        let Some(shown) = self.preview.picture.as_ref() else {
            return table;
        };
        // Until the panel has been laid out once its size is unknown: the picture waits for that one frame.
        let size = cx.viewport(PANEL).map_or((0.0, 0.0), |size| (size.width, size.height));
        let share = self.preview.share();
        let part = |grow: f32| LayoutStyle {
            grow,
            basis: Dimension::Px(0.0),
            ..LayoutStyle::default()
        };
        let area_width = cx.viewport(AREA).map_or(0.0, |size| size.width);
        let splitter = Element::container(SPLITTER)
            .named("Preview splitter")
            .layout(LayoutStyle {
                size: Size {
                    width: Dimension::Px(SPLITTER_WIDTH),
                    height: Dimension::Auto,
                },
                shrink: 0.0,
                ..LayoutStyle::default()
            })
            .style(Style {
                fill: Some(Token::new(tokens::TOOLBAR_DIVIDER)),
                ..Style::default()
            })
            .cursor(Cursor::ColResize)
            .on_drag(move |drag| Msg::PreviewSplit(drag.dx, area_width));
        Element::container(AREA)
            .layout(LayoutStyle {
                direction: FlexDirection::Row,
                grow: 1.0,
                size: Size {
                    width: Dimension::Auto,
                    height: Dimension::Px(0.0),
                },
                ..LayoutStyle::default()
            })
            .child(
                Element::container("results-half")
                    .layout(LayoutStyle {
                        direction: FlexDirection::Column,
                        overflow_x: Overflow::Clip,
                        ..part(1.0 - share)
                    })
                    .child(table),
            )
            .child(splitter)
            .child(
                Element::container(PANEL)
                    .layout(LayoutStyle {
                        // Only a node that can scroll has its size reported to the view.
                        overflow_x: Overflow::ScrollHidden,
                        overflow_y: Overflow::ScrollHidden,
                        ..part(share)
                    })
                    .child(picture(
                        "preview-picture".to_owned(),
                        Some(&shown.source),
                        contain(size.0, size.1, shown.size),
                    )),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dragging_the_splitter_moves_the_share_within_its_limits() {
        let mut preview = ImagePreview::default();
        preview.drag_splitter(-100.0, 1000.0);
        assert!((preview.share() - 0.6).abs() < 1e-6);
        preview.drag_splitter(5000.0, 1000.0);
        assert!((preview.share() - MIN_SHARE).abs() < 1e-6);
        preview.drag_splitter(-5000.0, 1000.0);
        assert!((preview.share() - MAX_SHARE).abs() < 1e-6);
    }

    fn preview(source: &str) -> Preview {
        Preview {
            source: source.to_owned(),
            size: (10, 10),
            thumbnail: None,
        }
    }

    #[test]
    fn the_picture_shown_stays_until_the_next_one_replaces_it() {
        let mut state = ImagePreview::default();
        state.show("a", preview("a-source"));
        state.path = Some("b".to_owned());
        assert!(state.picture.is_some(), "while b is decoded a stays, nothing blinks");
        state.show("b", preview("b-source"));
        assert_eq!(
            state.picture.as_ref().map(|shown| shown.source.as_str()),
            Some("b-source")
        );
        assert_eq!(state.shown.as_deref(), Some("b"));
        state.forget();
        assert!(state.picture.is_none() && state.shown.is_none());
    }
}
