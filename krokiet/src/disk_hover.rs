//! The card that follows the pointer over the Disk Usage treemap: the name of the item under it, its size and share,
//! its kind and its path, as Krokiet's hover card.

use zelazo::{
    app::{Element, ViewCx},
    ir::{
        Align, Dimension, Edges, FlexDirection, Layer, LayoutStyle, Overflow, Role, Size, Style, Token,
        tokens::{color, radius, typography},
    },
    theme::Color,
};

use crate::{
    Msg,
    disk_select::{exact, share},
    disk_tree::{Category, Tile, TileKind, format_size},
    disk_usage::DiskState,
    widgets::{
        controls::{absolute, fixed, style, verbatim_line},
        table::elide,
        tokens,
    },
};

const MIN_TEXT: f32 = 260.0;
const MAX_TEXT: f32 = 520.0;
const CHART_MARGIN: f32 = 60.0;
const GAP: f32 = 14.0;
const BELOW: f32 = 22.0;
const ABOVE: f32 = 10.0;
const PADDING: f32 = 10.0;
const ROW_GAP: f32 = 6.0;
const ACCENT_WIDTH: f32 = 4.0;
const TITLE_HEIGHT: f32 = 20.0;
const LINE_HEIGHT: f32 = 18.0;
const PILL_PADDING: f32 = 8.0;
const PILL_ALPHA: f32 = 0.28;
const FACTS_GAP: f32 = 8.0;
const FALLBACK_CHAR: f32 = 7.0;
const HEIGHT: f32 = 2.0 * PADDING + TITLE_HEIGHT + LINE_HEIGHT + 1.0 + LINE_HEIGHT + 3.0 * ROW_GAP;

/// What the card says about an item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemInfo {
    pub title: String,
    pub size: String,
    pub share: String,
    pub kind: String,
    pub path: String,
    pub color: Color,
}

impl DiskState {
    /// The card of the item at `path` (names from the scanned root); `None` for what is not in the tree.
    pub fn item_info(&self, path: &[String]) -> Option<ItemInfo> {
        let tree = self.tree.as_ref()?;
        let node = exact(tree, path)?;
        Some(ItemInfo {
            title: crate::disk_usage::named(node),
            size: format_size(node.size),
            share: share(node.size, tree.size),
            kind: if node.is_folder() {
                "Folder".to_owned()
            } else {
                format!("File - {}", node.category.label())
            },
            path: self.disk_path(path)?.display().to_string(),
            color: if node.is_folder() {
                Category::Folder.color()
            } else {
                node.category.color()
            },
        })
    }

    /// The card of a box of the treemap: the entries too small for a box of their own are not in the tree, so they
    /// are described by the box.
    pub fn tile_info(&self, tile: &Tile) -> Option<ItemInfo> {
        let absolute: Vec<String> = self.zoom.iter().cloned().chain(tile.path.names()).collect();
        let TileKind::Small(count) = tile.kind else {
            return self.item_info(&absolute);
        };
        let tree = self.tree.as_ref()?;
        let parent = absolute.get(..absolute.len().checked_sub(1)?)?;
        Some(ItemInfo {
            title: if count == 1 {
                "1 small item".to_owned()
            } else {
                format!("{count} small items")
            },
            size: format_size(tile.size),
            share: share(tile.size, tree.size),
            kind: String::new(),
            path: self.disk_path(parent)?.display().to_string(),
            color: Category::Other.color(),
        })
    }
}

/// Where a card of `card` size goes for a pointer at `pointer` in a chart of `chart` size: right below it, or beside
/// and above it when there is no room.
pub fn card_position(pointer: (f32, f32), chart: (f32, f32), card: (f32, f32)) -> (f32, f32) {
    let x = if pointer.0 + GAP + card.0 > chart.0 {
        (pointer.0 - GAP - card.0).max(0.0)
    } else {
        pointer.0 + GAP
    };
    let y = if pointer.1 + BELOW + card.1 > chart.1 {
        (pointer.1 - ABOVE - card.1).max(0.0)
    } else {
        pointer.1 + BELOW
    };
    (x, y)
}

fn text_width(cx: &ViewCx, content: &str, typography: &str) -> f32 {
    cx.caret_offsets(content, typography)
        .and_then(|offsets| offsets.last().copied())
        .unwrap_or(content.chars().count() as f32 * FALLBACK_CHAR)
}

/// The card of the item under the pointer: each part on one line as long as the chart allows (a long path is cut
/// with an ellipsis at the end, not wrapped), the kind as a pill, as Krokiet's.
pub fn card(cx: &ViewCx, info: &ItemInfo, pointer: (f32, f32), chart: (f32, f32)) -> Element<Msg> {
    let limit = MIN_TEXT.max(MAX_TEXT.min(chart.0 - CHART_MARGIN));
    let fit = |content: &str, typography: &str, room: f32| elide(cx, content, room, typography);
    let title = fit(&info.title, tokens::BOLD, limit - ACCENT_WIDTH - FACTS_GAP);
    let path = fit(&info.path, tokens::SMALL, limit);
    let kind_width = if info.kind.is_empty() {
        0.0
    } else {
        text_width(cx, &info.kind, tokens::SMALL) + 2.0 * PILL_PADDING
    };
    let facts_width = text_width(cx, &info.size, tokens::BOLD)
        + FACTS_GAP
        + text_width(cx, &info.share, typography::BODY)
        + if kind_width > 0.0 { FACTS_GAP + kind_width } else { 0.0 };
    let title_width = ACCENT_WIDTH + FACTS_GAP + text_width(cx, &title, tokens::BOLD);
    let content = title_width
        .max(facts_width)
        .max(text_width(cx, &path, tokens::SMALL))
        .min(limit);
    let width = content + 2.0 * PADDING;
    let line = |key: &str, content: &str, typography: &'static str, tint: &'static str, height: f32| {
        verbatim_line(format!("disk-hover-{key}"), content, typography, tint).layout(LayoutStyle {
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(height),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
    };
    let accent = Element::container("disk-hover-accent")
        .layout(LayoutStyle {
            size: fixed(ACCENT_WIDTH, TITLE_HEIGHT),
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(color_token(info.color)),
            ..Style::default()
        });
    let title_row = Element::container("disk-hover-title-row")
        .layout(LayoutStyle {
            gap: FACTS_GAP,
            align_items: Align::Center,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(accent)
        .child(line("title", &title, tokens::BOLD, color::ON_SURFACE, TITLE_HEIGHT));
    let mut facts = Element::container("disk-hover-facts-row")
        .layout(LayoutStyle {
            gap: FACTS_GAP,
            align_items: Align::Center,
            size: Size {
                width: Dimension::Px(content),
                height: Dimension::Px(LINE_HEIGHT),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(line("size", &info.size, tokens::BOLD, color::ON_SURFACE, LINE_HEIGHT))
        .child(line("share", &info.share, typography::BODY, tokens::HINT, LINE_HEIGHT))
        .child(Element::container("disk-hover-facts-fill").layout(LayoutStyle {
            grow: 1.0,
            ..LayoutStyle::default()
        }));
    if kind_width > 0.0 {
        facts = facts.child(
            Element::container("disk-hover-kind-pill")
                .layout(LayoutStyle {
                    padding: Edges::symmetric(0.0, PILL_PADDING),
                    align_items: Align::Center,
                    size: Size {
                        width: Dimension::Auto,
                        height: Dimension::Px(LINE_HEIGHT),
                    },
                    shrink: 0.0,
                    ..LayoutStyle::default()
                })
                .style(Style {
                    fill: Some(color_token(Color {
                        a: (PILL_ALPHA * 255.0) as u8,
                        ..info.color
                    })),
                    ..Style::default()
                })
                .child(line("kind", &info.kind, tokens::SMALL, color::ON_SURFACE, LINE_HEIGHT)),
        );
    }
    let divider = Element::container("disk-hover-divider")
        .layout(LayoutStyle {
            size: Size {
                width: Dimension::Px(content),
                height: Dimension::Px(1.0),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(tokens::DISK_LINE)),
            ..Style::default()
        });
    let at = card_position(pointer, chart, (width, HEIGHT));
    Element::new("disk-hover", Role::Tooltip)
        .layer(Layer::Tooltip)
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            gap: ROW_GAP,
            padding: Edges::all(PADDING),
            overflow_x: Overflow::Clip,
            overflow_y: Overflow::Clip,
            ..absolute(at.0, at.1, width, HEIGHT)
        })
        .style(style(Some(tokens::POPUP), Some(tokens::DISK_LINE), Some(radius::MD)))
        .child(title_row)
        .child(facts)
        .child(divider)
        .child(line("path", &path, tokens::SMALL, tokens::HINT, LINE_HEIGHT))
}

fn color_token(color: Color) -> zelazo::ir::Token {
    zelazo::ir::Token::new(color.to_hex())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::disk_tree;

    #[test]
    fn the_card_keeps_inside_the_chart() {
        let chart = (800.0, 600.0);
        let card = (300.0, HEIGHT);
        assert_eq!(card_position((100.0, 100.0), chart, card), (100.0 + GAP, 100.0 + BELOW));
        let (x, y) = card_position((790.0, 590.0), chart, card);
        assert!(x + card.0 <= chart.0 && y + card.1 <= chart.1);
    }

    #[test]
    fn an_item_of_the_tree_has_a_card_and_a_missing_one_has_none() {
        let state = DiskState {
            tree: Some(disk_tree::sample()),
            ..DiskState::default()
        };
        let folder = state.tree.as_ref().unwrap().children[0].name.clone();
        let info = state.item_info(std::slice::from_ref(&folder)).unwrap();
        assert_eq!(info.title, folder);
        assert_eq!(info.kind, "Folder");
        assert!(state.item_info(&["no such item".to_owned()]).is_none());
    }
}
