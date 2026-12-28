//! The Rings view of Disk Usage: the tree list with its folders that open, beside the sunburst of the same tree.

use krokiet_zelazo_widgets::{
    controls::{absolute, fixed, style, text, text_line},
    tokens,
};
use zelazo::{
    app::{Element, Key, ViewCx},
    ir::{
        Align, Cursor, Dimension, Edges, FlexDirection, Justify, LayoutStyle, Overflow, Role, Size, Style, Token,
        tokens::{color, radius, typography},
    },
};

use crate::{
    Msg,
    disk_tree::{self, Node, Sector},
    disk_usage::{DiskState, hex},
};

const TREE_WIDTH: f32 = 340.0;
const TREE_ROW: f32 = 24.0;
/// Room left at the sides of the name in the middle of the rings.
const CENTER_MARGIN: f32 = 16.0;
const ARC_INSET: f32 = 1.25;
const OUTLINE_WIDTH: f32 = 2.0;

/// A key that moves in the tree list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeKey {
    Up,
    Down,
    Left,
    Right,
}

impl TreeKey {
    pub fn of(key: Key) -> Option<Self> {
        match key {
            Key::Up => Some(Self::Up),
            Key::Down => Some(Self::Down),
            Key::Left => Some(Self::Left),
            Key::Right => Some(Self::Right),
            _ => None,
        }
    }
}

impl DiskState {
    /// The rows the tree list shows, top down, by their names from the scanned root.
    fn visible_rows(&self) -> Vec<Vec<String>> {
        fn walk(state: &DiskState, node: &Node, path: &mut Vec<String>, depth: usize, rows: &mut Vec<Vec<String>>) {
            rows.push(path.clone());
            if depth > 0 && !state.expanded.contains(path.as_slice()) {
                return;
            }
            for child in &node.children {
                path.push(child.name.clone());
                walk(state, child, path, depth + 1, rows);
                path.pop();
            }
        }
        let mut rows = Vec::new();
        if let Some(tree) = self.shown() {
            walk(self, &tree, &mut self.zoom.clone(), 0, &mut rows);
        }
        rows
    }

    /// Arrows of the tree list: up and down move the pick, right opens a folder or enters it, left closes it or goes to its parent.
    pub fn navigate(&mut self, key: TreeKey) {
        let rows = self.visible_rows();
        let Some(first) = rows.first() else {
            return;
        };
        let Some(index) = self
            .selected
            .as_ref()
            .and_then(|path| rows.iter().position(|row| row == path))
        else {
            self.selected = Some(first.clone());
            return;
        };
        let Some(path) = rows.get(index).cloned() else {
            return;
        };
        let has_children = self
            .tree
            .as_ref()
            .is_some_and(|tree| !tree.descend(&path).children.is_empty() && tree.descend(&path).is_folder());
        let open = path == self.zoom || self.expanded.contains(&path);
        let target = match key {
            TreeKey::Up => index.checked_sub(1),
            TreeKey::Down => Some(index + 1),
            TreeKey::Right if has_children && !open => {
                self.expanded.insert(path);
                return;
            }
            TreeKey::Right => has_children.then_some(index + 1),
            TreeKey::Left if has_children && open && path != self.zoom => {
                self.expanded.remove(&path);
                return;
            }
            TreeKey::Left => rows
                .iter()
                .rposition(|row| row.len() + 1 == path.len() && path.starts_with(row)),
        };
        if let Some(row) = target.and_then(|target| rows.get(target)) {
            self.selected = Some(row.clone());
        }
    }

    pub fn toggle_expanded(&mut self, path: Vec<String>) {
        if !self.expanded.remove(&path) {
            self.expanded.insert(path);
        }
    }
}

struct TreeRows<'a> {
    cx: &'a ViewCx,
    state: &'a DiskState,
    total: u64,
}

impl TreeRows<'_> {
    fn is_open(&self, path: &[String], depth: usize) -> bool {
        depth == 0 || self.state.expanded.contains(path)
    }
}

fn tree_rows(rows_of: &TreeRows, node: &Node, path: &[String], depth: usize, rows: &mut Vec<Element<Msg>>) {
    let (cx, total) = (rows_of.cx, rows_of.total);
    let open = rows_of.is_open(path, depth);
    let key = format!("disk-row-{}", rows.len());
    let share = if total > 0 {
        node.size as f32 / total as f32
    } else {
        0.0
    };
    let chevron = if node.is_folder() && !node.children.is_empty() {
        let points = if open {
            vec![[1.0, 2.0], [5.0, 6.0], [9.0, 2.0]]
        } else {
            vec![[3.0, 1.0], [7.0, 5.0], [3.0, 9.0]]
        };
        Element::polyline(format!("{key}-chevron"), points, 1.4).style(Style {
            foreground: Some(Token::new(color::ON_SURFACE)),
            ..Style::default()
        })
    } else {
        Element::container(format!("{key}-chevron"))
    };
    let name = crate::disk_usage::named(node);
    // What is left of the row for the name: the indent, the chevron, the dot, the bar, the size and the gaps.
    let room = TREE_WIDTH - 8.0 - 14.0 * depth as f32 - 10.0 - 7.0 - 56.0 - 70.0 - 4.0 * 6.0;
    let name = krokiet_zelazo_widgets::table::elide(cx, &name, room, typography::BODY);
    let selected = rows_of.state.selected.as_deref() == Some(path);
    let expandable = node.is_folder() && !node.children.is_empty() && depth > 0;
    let chevron = if expandable {
        Element::container(format!("{key}-chevron-hit"))
            .layout(LayoutStyle {
                size: fixed(10.0, TREE_ROW),
                justify: Justify::Center,
                align_items: Align::Center,
                shrink: 0.0,
                ..LayoutStyle::default()
            })
            .child(chevron)
            .cursor(Cursor::Pointer)
            .on_press(Msg::DiskExpand(path.to_vec()))
    } else {
        chevron
    };
    let row = Element::container(key.clone())
        .layout(LayoutStyle {
            gap: 6.0,
            align_items: Align::Center,
            padding: Edges {
                left: 8.0 + 14.0 * depth as f32,
                right: 0.0,
                top: 0.0,
                bottom: 0.0,
            },
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(TREE_ROW),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(if expandable {
            chevron
        } else {
            chevron.layout(LayoutStyle {
                size: fixed(10.0, 10.0),
                shrink: 0.0,
                ..LayoutStyle::default()
            })
        })
        .child(
            Element::container(format!("{key}-dot"))
                .layout(LayoutStyle {
                    size: fixed(7.0, 7.0),
                    shrink: 0.0,
                    ..LayoutStyle::default()
                })
                .style(Style {
                    fill: Some(hex(node.color())),
                    radius: Some(Token::new(radius::FULL)),
                    ..Style::default()
                }),
        )
        .child(
            Element::container(format!("{key}-name-box"))
                .layout(LayoutStyle {
                    grow: 1.0,
                    basis: Dimension::Px(0.0),
                    overflow_x: Overflow::Clip,
                    ..LayoutStyle::default()
                })
                .child(text(format!("{key}-name"), name, typography::BODY, color::ON_SURFACE)),
        )
        .child(
            Element::container(format!("{key}-bar"))
                .layout(LayoutStyle {
                    size: fixed(56.0, 4.0),
                    shrink: 0.0,
                    ..LayoutStyle::default()
                })
                .style(style(Some(tokens::ROW), None, None))
                .child(
                    Element::container(format!("{key}-bar-share"))
                        .layout(LayoutStyle {
                            size: Size {
                                width: Dimension::Percent(share * 100.0),
                                height: Dimension::Px(4.0),
                            },
                            ..LayoutStyle::default()
                        })
                        .style(Style {
                            fill: Some(hex(node.color())),
                            ..Style::default()
                        }),
                ),
        )
        .child(
            Element::container(format!("{key}-size-box"))
                .layout(LayoutStyle {
                    size: fixed(70.0, TREE_ROW),
                    justify: Justify::End,
                    align_items: Align::Center,
                    shrink: 0.0,
                    ..LayoutStyle::default()
                })
                .child(text(
                    format!("{key}-size"),
                    disk_tree::format_size(node.size),
                    typography::BODY,
                    color::ON_SURFACE,
                )),
        )
        .cursor(Cursor::Pointer)
        .on_press(Msg::DiskSelect(path.to_vec()))
        .on_context_menu({
            let path = path.to_vec();
            move |press| Msg::DiskRowMenu(path.clone(), press.x, press.y)
        });
    let row_menu = rows_of
        .state
        .menu
        .as_ref()
        .filter(|menu| menu.in_row && menu.path == path)
        .map(|menu| crate::disk_menu::view(menu, node.is_folder()));
    let row = row.with_children(row_menu);
    rows.push(if selected {
        row.style(style(Some(tokens::ROW_SELECTED), None, None))
    } else {
        row
    });
    if open {
        for child in &node.children {
            let mut child_path = path.to_vec();
            child_path.push(child.name.clone());
            tree_rows(rows_of, child, &child_path, depth + 1, rows);
        }
    }
}

/// Krokiet's outline round the picked arc: 2 px, lying `ARC_INSET` inside the edges to stay clear of the gaps.
fn selection_outline(
    state: &DiskState,
    sectors: &[Sector],
    center: (f32, f32),
    area: (f32, f32),
) -> Option<Element<Msg>> {
    let selected = state.selected.as_deref()?;
    let relative = selected.strip_prefix(state.zoom.as_slice())?;
    let sector = sectors.iter().find(|sector| sector.path == relative)?;
    let (inner, outer) = (sector.inner + ARC_INSET, sector.outer - ARC_INSET);
    let (start, end) = (sector.start + ARC_INSET / inner, sector.end - ARC_INSET / inner);
    if outer <= inner || end <= start {
        return None;
    }
    let inset = Sector {
        inner,
        outer,
        start,
        end,
        color: sector.color,
        path: Vec::new(),
    };
    let mut points = disk_tree::sector_points(&inset, center);
    points.extend(points.first().copied());
    Some(
        Element::polyline("disk-selected-sector", points, OUTLINE_WIDTH)
            .layout(absolute(0.0, 0.0, area.0, area.1))
            .style(Style {
                foreground: Some(Token::new(color::ON_SURFACE)),
                ..Style::default()
            }),
    )
}

pub(crate) fn rings(cx: &ViewCx, tree: &Node, size: (f32, f32), state: &DiskState, levels: usize) -> Element<Msg> {
    let mut rows = Vec::new();
    let rows_of = TreeRows {
        cx,
        state,
        total: tree.size,
    };
    tree_rows(&rows_of, tree, &state.zoom, 0, &mut rows);
    let list = Element::container("disk-tree")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            size: fixed(TREE_WIDTH, size.1),
            overflow_x: Overflow::Clip,
            overflow_y: Overflow::Scroll,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .on_key(|key, _| TreeKey::of(key).map(Msg::DiskKey))
        .with_children(rows);
    let chart = (size.0 - TREE_WIDTH - 5.0).max(1.0);
    let center = (chart / 2.0, size.1 / 2.0);
    let outer = chart.min(size.1) / 2.0 * 0.86;
    let hole = outer * 0.49;
    let shown = levels.min(tree.depth() - 1).max(1);
    let width = (outer - hole) / shown as f32;
    let sectors = state.sectors(hole, width, levels).unwrap_or_default();
    let mut parts: Vec<Element<Msg>> = sectors
        .iter()
        .enumerate()
        .flat_map(|(index, sector)| {
            disk_tree::fill_pieces(sector)
                .into_iter()
                .enumerate()
                .map(move |(piece, part)| {
                    let key = if piece == 0 {
                        format!("disk-sector-{index}")
                    } else {
                        format!("disk-sector-{index}-piece-{piece}")
                    };
                    Element::polyline(key, disk_tree::sector_points(&part, center), 0.0)
                        .layout(absolute(0.0, 0.0, chart, size.1))
                        .style(Style {
                            fill: Some(hex(sector.color)),
                            ..Style::default()
                        })
                })
        })
        .collect();
    // A thin line of the background between sectors, as Krokiet's rasterizer leaves a pixel's gap.
    parts.extend(sectors.iter().enumerate().map(|(index, sector)| {
        let points = disk_tree::sector_points(sector, center);
        let mut closed = points;
        if let Some(first) = closed.first().copied() {
            closed.push(first);
        }
        Element::polyline(format!("disk-sector-{index}-edge"), closed, 1.0)
            .layout(absolute(0.0, 0.0, chart, size.1))
            .style(Style {
                foreground: Some(Token::new(color::BACKGROUND)),
                ..Style::default()
            })
    }));
    parts.extend(selection_outline(state, &sectors, center, (chart, size.1)));
    let label = Element::container("disk-center")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            align_items: Align::Center,
            justify: Justify::Center,
            overflow_x: Overflow::Clip,
            ..absolute(center.0 - hole, center.1 - 20.0, 2.0 * hole, 40.0)
        })
        .child(text_line(
            "disk-center-size",
            disk_tree::format_size(tree.size),
            typography::BODY,
            color::ON_SURFACE,
        ))
        .child(text_line(
            "disk-center-name",
            krokiet_zelazo_widgets::table::elide(
                cx,
                &crate::disk_usage::named(tree),
                2.0 * hole - CENTER_MARGIN,
                tokens::SMALL,
            ),
            tokens::SMALL,
            color::ON_SURFACE_MUTED,
        ));
    parts.push(label);
    let pointer = cx
        .is_hovered("disk-sunburst")
        .then(|| cx.pointer_over("disk-sunburst"))
        .flatten();
    let under: Option<Vec<String>> = pointer
        .and_then(|point| disk_tree::sector_at(&sectors, center, point))
        .map(|sector| state.zoom.iter().chain(&sector.path).cloned().collect());
    let card = pointer.zip(under.as_ref()).and_then(|(point, path)| {
        let info = state.item_info(path)?;
        Some(crate::disk_hover::card(cx, &info, point, (chart, size.1)))
    });
    let picked = {
        let (sectors, zoom, current) = (
            sectors.clone(),
            state.zoom.clone(),
            state.selected.clone().unwrap_or_default(),
        );
        move |at: (f32, f32)| {
            disk_tree::sector_at(&sectors, center, at).map_or_else(
                || current.clone(),
                |sector| zoom.iter().chain(&sector.path).cloned().collect::<Vec<_>>(),
            )
        }
    };
    let (select, context) = (picked.clone(), picked);
    let menu = state
        .menu
        .as_ref()
        .filter(|menu| !menu.in_row)
        .map(|menu| crate::disk_menu::view(menu, state.selected_node().is_some_and(Node::is_folder)));
    Element::container("disk-rings-area")
        .layout(LayoutStyle {
            gap: 5.0,
            size: fixed(size.0, size.1),
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(list)
        .child(
            Element::new("disk-sunburst", Role::Canvas)
                .named("Rings")
                .layout(LayoutStyle {
                    size: fixed(chart, size.1),
                    shrink: 0.0,
                    ..LayoutStyle::default()
                })
                .with_children(parts)
                .with_children(card)
                .cursor(Cursor::Pointer)
                .on_pointer_down(move |press| {
                    let path = select((press.x, press.y));
                    if press.clicks >= 2 {
                        Msg::DiskOpen(path)
                    } else {
                        Msg::DiskSelect(path)
                    }
                })
                .wheel_zooms()
                .on_pinch(move |pinch| Msg::DiskWheel(pinch.scale > 1.0))
                .on_context_menu(move |press| {
                    Msg::DiskMenu(context((press.x, press.y)), TREE_WIDTH + 5.0 + press.x, press.y)
                }),
        )
        .with_children(menu)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> DiskState {
        DiskState {
            tree: Some(disk_tree::sample()),
            ..DiskState::default()
        }
    }

    #[test]
    fn the_arrows_walk_the_visible_rows_and_open_and_close_folders() {
        let mut state = state();
        state.navigate(TreeKey::Down);
        assert_eq!(state.selected, Some(Vec::new()));
        state.navigate(TreeKey::Down);
        let first = state.selected.clone().unwrap();
        assert_eq!(first.len(), 1);
        state.navigate(TreeKey::Up);
        assert_eq!(state.selected, Some(Vec::new()));
        state.navigate(TreeKey::Down);
        let folder = state
            .visible_rows()
            .into_iter()
            .find(|path| state.tree.as_ref().unwrap().descend(path).is_folder() && !path.is_empty())
            .unwrap();
        state.selected = Some(folder.clone());
        let before = state.visible_rows().len();
        state.navigate(TreeKey::Right);
        assert!(state.expanded.contains(&folder));
        assert!(state.visible_rows().len() > before);
        state.navigate(TreeKey::Right);
        assert_eq!(state.selected.as_ref().map(Vec::len), Some(folder.len() + 1));
        state.navigate(TreeKey::Left);
        assert_eq!(state.selected, Some(folder.clone()));
        state.navigate(TreeKey::Left);
        assert!(!state.expanded.contains(&folder));
        assert_eq!(state.visible_rows().len(), before);
    }
}
