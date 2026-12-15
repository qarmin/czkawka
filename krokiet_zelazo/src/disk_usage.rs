//! The Disk Usage tool: a toolbar (Treemap and Rings, view toggles, the file types in their colours, the zoom),
//! then the measured tree as a treemap with header bars, or as rings around the root with the tree listed beside.

use krokiet_zelazo_widgets::{
    controls::{absolute, accent_button, button, colored_icon, fixed, style, text},
    icons::Icon,
    tokens,
};
use zelazo::{
    app::{Element, ViewCx},
    ir::{
        Align, Cursor, Dimension, Edges, FlexDirection, Justify, LayoutStyle, Overflow, Role, Size, Style, Token,
        tokens::{color, radius, typography},
    },
};

use crate::{
    Msg,
    disk_detail::DiskView,
    disk_tree::{self, Area, Category, HEADER, Node, TreemapOptions},
};

const DIVIDER_HEIGHT: f32 = 20.0;
const TOOLBAR: f32 = 32.0;
const LOCATION: f32 = 33.0;
/// Krokiet's location row sits about 2 px lower than the centre of its height.
const LOCATION_TOP: f32 = 5.0;
const TYPE_BUTTON: f32 = 26.0;
const TYPE_ICON: f32 = 18.0;
/// Krokiet's `hint_color.with-alpha(0.45)`.
const INACTIVE_TOGGLE: &str = "color.hint/45";
const TREE_WIDTH: f32 = 340.0;
const TREE_ROW: f32 = 24.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Treemap,
    Rings,
}

/// The view toggles of the treemap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiskToggle {
    /// Folder names in a bar above their boxes.
    Headers,
    /// A frame around each folder as well, not only between the files.
    Borders,
}

/// What the zoom buttons and a click on a folder do to `DiskState::zoom`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiskZoom {
    Into(Vec<String>),
    Up,
    Reset,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DiskState {
    pub mode: Mode,
    pub tree: Option<Node>,
    /// Folder names from the scanned root down to the folder shown.
    pub zoom: Vec<String>,
}

impl Default for DiskState {
    fn default() -> Self {
        Self {
            mode: Mode::Treemap,
            tree: None,
            zoom: Vec::new(),
        }
    }
}

impl DiskState {
    pub fn zoom_to(&mut self, zoom: DiskZoom) {
        match zoom {
            DiskZoom::Into(path) => self.zoom = path,
            DiskZoom::Up => {
                self.zoom.pop();
            }
            DiskZoom::Reset => self.zoom.clear(),
        }
    }

    /// The folder shown: the scanned root descended along `zoom`.
    pub fn shown(&self) -> Option<&Node> {
        self.tree.as_ref().map(|tree| tree.descend(&self.zoom))
    }
}

fn hex(color: zelazo::theme::Color) -> Token {
    Token::new(color.to_hex())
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

fn toolbar(state: &DiskState, view: &DiskView) -> Element<Msg> {
    let mode = |key: &str, label: &str, target: Mode| {
        if state.mode == target {
            accent_button(key, label, Msg::DiskMode(target))
        } else {
            button(key, None, label, true, Msg::DiskMode(target))
        }
    };
    let types = Category::TYPES.iter().map(|category| {
        let icon = category.icon();
        let note = Msg::Note(format!("{icon}: highlighting a file type is not in the mock"));
        let key = format!("disk-type-{icon}");
        Element::new(key.clone(), Role::Button)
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
            .on_press(note)
            .child(colored_icon(
                format!("{key}-icon"),
                icon,
                category.color().to_hex(),
                TYPE_ICON,
            ))
    });
    let mut bar = Element::container("disk-toolbar")
        .layout(LayoutStyle {
            gap: 12.0,
            align_items: Align::Center,
            size: Size {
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
                .child(switch_icon(
                    "disk-headers",
                    Icon::FolderHeader,
                    view.headers,
                    DiskToggle::Headers,
                ))
                .child(switch_icon(
                    "disk-borders",
                    Icon::Borders,
                    view.borders,
                    DiskToggle::Borders,
                ))
                .child(toggle_icon(
                    "disk-extensions",
                    Icon::Extensions,
                    false,
                    Msg::Note("The list of extensions is not in the mock".to_owned()),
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
    bar.child(divider("disk-divider-end"))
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

/// The line under the toolbar: zoom out, back to the whole scan, and the folder shown.
fn location(state: &DiskState) -> Element<Msg> {
    let shown = state.shown().map_or("", |node| node.name.as_str());

    Element::container("disk-location")
        .layout(LayoutStyle {
            gap: 2.0,
            align_items: Align::Center,
            padding: Edges {
                top: LOCATION_TOP,
                ..Edges::all(0.0)
            },
            size: Size {
                width: Dimension::Auto,
                height: Dimension::Px(LOCATION),
            },
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(toggle_icon(
            "disk-zoom-up",
            Icon::ZoomUp,
            false,
            Msg::DiskZoom(DiskZoom::Up),
        ))
        .child(toggle_icon(
            "disk-zoom-reset",
            Icon::ZoomReset,
            false,
            Msg::DiskZoom(DiskZoom::Reset),
        ))
        .child(text("disk-zoom", shown, typography::BODY, color::ON_SURFACE))
}

fn treemap(tree: &Node, size: (f32, f32), state: &DiskState, view: &DiskView) -> Element<Msg> {
    let (headers, borders) = (view.headers, view.borders);
    let area = Area {
        x: 0.0,
        y: 0.0,
        width: size.0,
        height: size.1,
    };
    let tiles = disk_tree::treemap(
        tree,
        area,
        &TreemapOptions {
            headers,
            group_fraction: 10_f64.powi(-i32::try_from(view.detail.group_exponent).unwrap_or(6)),
            min_item_px: view.detail.min_item_px as f32,
            folder_block_px: view.detail.folder_block_px as f32,
        },
    );
    let children = tiles.into_iter().enumerate().map(|(index, tile)| {
        let key = format!("disk-tile-{index}");
        let a = overlap_neighbour_borders(tile.area, tile.header.is_none());
        let element = Element::container(key.clone())
            .layout(LayoutStyle {
                padding: Edges {
                    left: 4.0,
                    right: 0.0,
                    top: 0.0,
                    bottom: 0.0,
                },
                align_items: Align::Center,
                overflow_x: Overflow::Clip,
                overflow_y: Overflow::Clip,
                ..absolute(a.x, a.y, a.width, if tile.header.is_some() { HEADER } else { a.height })
            })
            .style(Style {
                fill: Some(hex(tile.color)),
                border: (borders || tile.header.is_none()).then(|| Token::new(tokens::DISK_LINE)),
                ..Style::default()
            });
        let element = if tile.path.is_empty() || tile.path == state.zoom {
            element
        } else {
            element.cursor(Cursor::Pointer).on_press(Msg::DiskZoom(DiskZoom::Into(
                state.zoom.iter().chain(&tile.path).cloned().collect(),
            )))
        };
        match tile.header {
            // One line, cut where the box ends, as Krokiet's header bars.
            Some(label) => element.child(
                text(format!("{key}-label"), label, tokens::SMALL, tokens::DISK_HEADER_TEXT).layout(LayoutStyle {
                    shrink: 0.0,
                    ..LayoutStyle::default()
                }),
            ),
            None => element,
        }
    });
    Element::new("disk-treemap-area", Role::Image)
        .named("Treemap")
        .layout(LayoutStyle {
            size: fixed(size.0, size.1),
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .with_children(children)
}

fn tree_rows(cx: &ViewCx, node: &Node, depth: usize, total: u64, rows: &mut Vec<Element<Msg>>) {
    let key = format!("disk-row-{}", rows.len());
    let share = if total > 0 {
        node.size as f32 / total as f32
    } else {
        0.0
    };
    let chevron = if node.is_folder() && !node.children.is_empty() {
        let points = if depth == 0 {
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
    let name = if depth == 0 {
        crate::data::HOME.to_owned()
    } else {
        node.name.clone()
    };
    // What is left of the row for the name: the indent, the chevron, the dot, the bar, the size and the gaps.
    let room = TREE_WIDTH - 8.0 - 14.0 * depth as f32 - 10.0 - 7.0 - 56.0 - 70.0 - 4.0 * 6.0;
    let name = krokiet_zelazo_widgets::table::elide(cx, &name, room, typography::BODY);
    rows.push(
        Element::container(key.clone())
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
            .child(chevron.layout(LayoutStyle {
                size: fixed(10.0, 10.0),
                shrink: 0.0,
                ..LayoutStyle::default()
            }))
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
            ),
    );
    if depth == 0 {
        for child in &node.children {
            tree_rows(cx, child, depth + 1, total, rows);
        }
    }
}

fn depth(node: &Node) -> usize {
    1 + node.children.iter().map(depth).max().unwrap_or(0)
}

fn rings(cx: &ViewCx, tree: &Node, size: (f32, f32), levels: usize) -> Element<Msg> {
    let mut rows = Vec::new();
    tree_rows(cx, tree, 0, tree.size, &mut rows);
    let list = Element::container("disk-tree")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            size: fixed(TREE_WIDTH, size.1),
            overflow_y: Overflow::Scroll,
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .with_children(rows);
    let chart = (size.0 - TREE_WIDTH - 5.0).max(1.0);
    let center = (chart / 2.0, size.1 / 2.0);
    let outer = chart.min(size.1) / 2.0 * 0.86;
    let hole = outer * 0.49;
    let shown = levels.min(depth(tree) - 1).max(1);
    let width = (outer - hole) / shown as f32;
    let sectors = disk_tree::sunburst(tree, hole, width, levels);
    let mut parts: Vec<Element<Msg>> = sectors
        .iter()
        .enumerate()
        .map(|(index, sector)| {
            let points = disk_tree::sector_points(sector, center);
            Element::polyline(format!("disk-sector-{index}"), points, 0.0)
                .layout(absolute(0.0, 0.0, chart, size.1))
                .style(Style {
                    fill: Some(hex(sector.color)),
                    ..Style::default()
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
    let label = Element::container("disk-center")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            align_items: Align::Center,
            justify: Justify::Center,
            ..absolute(center.0 - hole, center.1 - 20.0, 2.0 * hole, 40.0)
        })
        .child(text(
            "disk-center-size",
            disk_tree::format_size(tree.size),
            typography::BODY,
            color::ON_SURFACE,
        ))
        .child(text(
            "disk-center-name",
            tree.name.clone(),
            tokens::SMALL,
            color::ON_SURFACE_MUTED,
        ));
    parts.push(label);
    Element::container("disk-rings-area")
        .layout(LayoutStyle {
            gap: 5.0,
            size: fixed(size.0, size.1),
            shrink: 0.0,
            ..LayoutStyle::default()
        })
        .child(list)
        .child(
            Element::new("disk-sunburst", Role::Image)
                .named("Rings")
                .layout(LayoutStyle {
                    size: fixed(chart, size.1),
                    shrink: 0.0,
                    ..LayoutStyle::default()
                })
                .with_children(parts),
        )
}

pub fn view(cx: &ViewCx, state: &DiskState, view: &DiskView) -> Element<Msg> {
    let area_key = "disk-area";
    let size = cx
        .viewport(area_key)
        .map_or((940.0, 580.0), |size| (size.width, size.height));
    let mut area = Element::container(area_key).layout(LayoutStyle {
        grow: 1.0,
        size: Size {
            width: Dimension::Auto,
            height: Dimension::Px(0.0),
        },
        overflow_x: Overflow::Clip,
        overflow_y: Overflow::Scroll,
        ..LayoutStyle::default()
    });
    if let Some(tree) = state.shown() {
        area = area.child(match state.mode {
            Mode::Treemap => treemap(tree, size, state, view),
            Mode::Rings => rings(cx, tree, size, view.levels),
        });
    }
    Element::container("disk-usage")
        .layout(LayoutStyle {
            direction: FlexDirection::Column,
            grow: 1.0,
            gap: 5.0,
            ..LayoutStyle::default()
        })
        .child(toolbar(state, view))
        .child(location(state))
        .child(area)
}

/// A tile's border is drawn inside it, so two neighbours would show a 2 px line where Krokiet draws one: the tile
/// reaches one pixel into the neighbour above and to the left, so the borders coincide.
fn overlap_neighbour_borders(mut area: Area, leaf: bool) -> Area {
    if leaf {
        if area.x > 0.5 {
            area.x -= 1.0;
            area.width += 1.0;
        }
        if area.y > 0.5 {
            area.y -= 1.0;
            area.height += 1.0;
        }
    }
    area
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sample_is_four_levels_deep() {
        assert_eq!(depth(&disk_tree::sample()), 5);
    }

    #[test]
    fn zooming_into_a_folder_shows_it_and_the_buttons_go_back() {
        let mut state = DiskState {
            tree: Some(disk_tree::sample()),
            ..DiskState::default()
        };
        state.zoom_to(DiskZoom::Into(vec!["Documents".to_owned(), "old".to_owned()]));
        assert_eq!(state.shown().map(|node| node.name.as_str()), Some("old"));
        state.zoom_to(DiskZoom::Up);
        assert_eq!(state.shown().map(|node| node.name.as_str()), Some("Documents"));
        state.zoom_to(DiskZoom::Reset);
        assert_eq!(state.shown().map(|node| node.name.as_str()), Some("data"));
    }

    #[test]
    fn treemap_tiles_of_folders_know_their_path() {
        let tiles = disk_tree::treemap(
            &disk_tree::sample(),
            Area {
                x: 0.0,
                y: 0.0,
                width: 900.0,
                height: 600.0,
            },
            &TreemapOptions::default(),
        );
        assert!(tiles.iter().any(|tile| tile.path == ["Documents"]));
    }
}
