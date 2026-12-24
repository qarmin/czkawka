//! The list of extensions beside the Disk Usage chart: what each one takes below the shown folder, and the fading of
//! the files of the others in the chart when one is picked.

use czkawka_core::tools::disk_usage::extensions::extension_of;
use krokiet_zelazo_widgets::{
    controls::{fixed, style, text},
    tokens,
};
use zelazo::{
    app::Element,
    ir::{
        Align, Cursor, Dimension, Edges, FlexDirection, LayoutStyle, Overflow, Role, Size, State, Style, Token,
        tokens::{color, radius, typography},
    },
};

use crate::{
    Msg,
    disk_tree::{Category, Node, format_size},
    disk_usage::DiskState,
};

pub const PANEL_WIDTH: f32 = 260.0;
pub const NO_EXTENSION: &str = "(no extension)";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExtensionRow {
    pub extension: String,
    pub size: u64,
    pub count: u64,
    pub category: Category,
}

impl ExtensionRow {
    pub fn label(&self) -> String {
        if self.extension.is_empty() {
            NO_EXTENSION.to_owned()
        } else {
            format!(".{}", self.extension)
        }
    }
}

impl Node {
    /// Extensions of all files below the node, biggest first.
    pub fn extension_rows(&self) -> Vec<ExtensionRow> {
        let mut rows: Vec<ExtensionRow> = Vec::new();
        let mut pending = vec![self];
        while let Some(node) = pending.pop() {
            if node.is_folder() {
                pending.extend(&node.children);
                continue;
            }
            let extension = extension_of(&node.name);
            if let Some(row) = rows.iter_mut().find(|row| row.extension == *extension) {
                row.size += node.size;
                row.count += 1;
            } else {
                rows.push(ExtensionRow {
                    extension: extension.into_owned(),
                    size: node.size,
                    count: 1,
                    category: node.category,
                });
            }
        }
        rows.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.extension.cmp(&b.extension)));
        rows
    }

    /// The node with every file of another extension turned into a faded one.
    pub fn faded_except(&self, extension: &str) -> Self {
        let mut node = self.clone();
        node.fade_except(extension);
        node
    }

    fn fade_except(&mut self, extension: &str) {
        if self.is_folder() {
            for child in &mut self.children {
                child.fade_except(extension);
            }
        } else if *extension_of(&self.name) != *extension {
            self.category = Category::Faded;
        }
        self.forget_totals();
    }
}

const ROW: f32 = 26.0;
const SWATCH: f32 = 10.0;
const SIZE_WIDTH: f32 = 72.0;
const COUNT_WIDTH: f32 = 48.0;

fn row_view(index: usize, row: &ExtensionRow, picked: bool) -> Element<Msg> {
    let key = format!("disk-extension-{index}");
    let swatch = Element::container(format!("{key}-swatch"))
        .layout(LayoutStyle {
            size: fixed(SWATCH, SWATCH),
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(Style {
            fill: Some(Token::new(row.category.color().to_hex())),
            ..style(None, None, Some(radius::SM))
        });
    let cell = |suffix: &str, content: String, width: Option<f32>| {
        let mut cell = text(format!("{key}-{suffix}"), content, typography::BODY, color::ON_SURFACE);
        if let Some(width) = width {
            cell = cell.layout(LayoutStyle {
                size: Size {
                    width: Dimension::Px(width),
                    height: Dimension::Auto,
                },
                shrink: 0.0,
                ..LayoutStyle::default()
            });
        }
        cell
    };
    Element::new(key.clone(), Role::Button)
        .named(row.label())
        .layout(LayoutStyle {
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(ROW),
            },
            gap: 6.0,
            align_items: Align::Center,
            padding: Edges {
                left: 6.0,
                right: 6.0,
                ..Edges::default()
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(picked.then_some(tokens::TAB_ITEM), None, None))
        .state(State {
            selected: picked,
            ..State::default()
        })
        .cursor(Cursor::Pointer)
        .on_press(Msg::DiskHighlight(row.extension.clone()))
        .child(swatch)
        .child(cell("name", row.label(), None).layout(LayoutStyle {
            grow: 1.0,
            overflow_x: Overflow::Clip,
            ..LayoutStyle::default()
        }))
        .child(cell("size", format_size(row.size), Some(SIZE_WIDTH)))
        .child(cell("count", row.count.to_string(), Some(COUNT_WIDTH)))
}

/// The panel beside the chart: one row per extension, the picked one marked.
pub fn panel(state: &DiskState) -> Element<Msg> {
    Element::container("disk-extensions-panel")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            size: Size {
                width: Dimension::Px(PANEL_WIDTH),
                height: Dimension::Auto,
            },
            overflow_y: Overflow::Scroll,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .style(style(None, Some(tokens::DISK_LINE), None))
        .with_children(
            state
                .extension_rows()
                .iter()
                .flat_map(|rows| rows.iter())
                .enumerate()
                .map(|(index, row)| row_view(index, row, state.highlight.as_deref() == Some(row.extension.as_str()))),
        )
}

#[cfg(test)]
mod tests {
    use crate::disk_tree;

    #[test]
    fn extensions_are_summed_and_the_others_fade() {
        let tree = disk_tree::sample();
        let rows = tree.extension_rows();
        assert!(!rows.is_empty());
        assert_eq!(rows.iter().map(|row| row.size).sum::<u64>(), tree.size);
        assert!(rows.windows(2).all(|pair| pair[0].size >= pair[1].size));
        let picked = &rows[0].extension;
        let faded = tree.faded_except(picked);
        let remaining = faded.extension_rows();
        let kept: u64 = remaining
            .iter()
            .filter(|row| row.category != super::Category::Faded)
            .map(|row| row.size)
            .sum();
        assert_eq!(kept, rows[0].size);
    }
}
