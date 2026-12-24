//! The widget gallery of the screenshot mode (`ui/gallery.slint`). Slint derives hover, press and focus from the pointer
//! and the focus owner, and the window has only one of each, so every such cell is shown on its own: the pointer is
//! moved onto it, the window is photographed and the cell is copied into the picture of the page.

use std::{
    cell::RefCell,
    collections::HashMap,
    path::Path,
    rc::Rc,
    time::{Duration, Instant},
};

use image::{GenericImage, GenericImageView, RgbaImage};
use log::{error, info};
use slint::{
    ComponentHandle, LogicalPosition, SharedString,
    platform::{Key, PointerEventButton, WindowEvent},
};

use crate::{GalleryState, MainWindow};

pub const PAGES: usize = 6;
const SETTLE: Duration = Duration::from_millis(700);
const BLIT_MARGIN: f32 = 3.0;
const FOCUSABLE_BIT: i32 = 1;
const PARKED: LogicalPosition = LogicalPosition { x: 1.0, y: 1.0 };

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Look {
    Hovered,
    Pressed,
    Focused,
}

impl Look {
    const ALL: [Self; 3] = [Self::Hovered, Self::Pressed, Self::Focused];
    /// The column of the cell in the matrix, the first being `rest`.
    const fn column(self) -> i32 {
        match self {
            Self::Hovered => 1,
            Self::Pressed => 2,
            Self::Focused => 3,
        }
    }
}

#[derive(Clone, Copy)]
struct Rect {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    aim: f32,
    hold: Duration,
    release_in_place: bool,
    aim_y: f32,
}

impl Rect {
    /// Widgets sit at the left edge of their cell and many are narrower than half of it, so the pointer aims near the left.
    fn aim(self) -> LogicalPosition {
        let y = if self.aim_y > 0.0 {
            self.aim_y
        } else {
            self.height / 2.0
        };
        LogicalPosition::new(self.x + self.aim.min(self.width / 2.0), self.y + y)
    }
}

type Cells = Rc<RefCell<HashMap<(i32, i32), Rect>>>;

struct Probe {
    look: Look,
    rect: Rect,
}

enum Phase {
    Settling(Instant),
    Probing { index: usize, acted: Option<Instant> },
}

pub struct Gallery {
    cells: Cells,
    phase: Phase,
    canvas: Option<RgbaImage>,
    probes: Vec<Probe>,
}

fn dispatch(app: &MainWindow, event: WindowEvent) {
    app.window().dispatch_event(event);
}

fn snapshot(app: &MainWindow) -> Result<RgbaImage, String> {
    let buffer = app.window().take_snapshot().map_err(|error| error.to_string())?;
    RgbaImage::from_raw(buffer.width(), buffer.height(), buffer.as_bytes().to_vec())
        .ok_or_else(|| "snapshot has an unexpected size".to_owned())
}

impl Gallery {
    pub fn begin(app: &MainWindow, page: usize) -> Self {
        let cells = Cells::default();
        let sink = Rc::clone(&cells);
        let state = app.global::<GalleryState>();
        state.on_cell(
            move |key, look, x, y, width, height, aim, hold, release_in_place, aim_y| {
                let hold = Duration::from_millis(u64::try_from(hold).unwrap_or(0));
                sink.borrow_mut().insert(
                    (key, look),
                    Rect {
                        x,
                        y,
                        width,
                        height,
                        aim,
                        hold,
                        release_in_place,
                        aim_y,
                    },
                );
            },
        );
        state.set_page(i32::try_from(page).expect("page fits"));
        Self {
            cells,
            phase: Phase::Settling(Instant::now()),
            canvas: None,
            probes: Vec::new(),
        }
    }

    pub fn end(app: &MainWindow) {
        app.global::<GalleryState>().set_page(-1);
    }

    fn plan(&self) -> Vec<Probe> {
        let cells = self.cells.borrow();
        let mut keys: Vec<_> = cells
            .keys()
            .filter(|(_, look)| *look == 0)
            .map(|(key, _)| *key)
            .collect();
        keys.sort_by(|a, b| cells[&(*a, 0)].y.total_cmp(&cells[&(*b, 0)].y));
        let mut probes = Vec::new();
        for look in Look::ALL {
            for key in &keys {
                if look == Look::Focused && key & FOCUSABLE_BIT == 0 {
                    continue;
                }
                if let Some(rect) = cells.get(&(*key, look.column())) {
                    probes.push(Probe { look, rect: *rect });
                }
            }
        }
        probes
    }

    fn act(app: &MainWindow, probe: &Probe) {
        let target = probe.rect.aim();
        dispatch(app, WindowEvent::PointerMoved { position: target });
        match probe.look {
            Look::Hovered => {}
            Look::Pressed => dispatch(
                app,
                WindowEvent::PointerPressed {
                    position: target,
                    button: PointerEventButton::Left,
                },
            ),
            Look::Focused => {
                let tab = SharedString::from(Key::Tab);
                let back = SharedString::from(Key::Backtab);
                dispatch(
                    app,
                    WindowEvent::PointerPressed {
                        position: target,
                        button: PointerEventButton::Left,
                    },
                );
                Self::release(app, probe.rect);
                // A click focuses without the visible ring; leaving and re-entering by Tab gives the keyboard focus
                let right = SharedString::from(Key::RightArrow);
                // Focus by Tab selects the whole text; the arrow collapses it. The caret blink is in its dark half by the time of the photo
                for text in [back, tab, right] {
                    dispatch(app, WindowEvent::KeyPressed { text: text.clone() });
                    dispatch(app, WindowEvent::KeyReleased { text });
                }
            }
        }
    }

    /// Lets go of the pointer away from every cell, so that nothing is clicked.
    fn release(app: &MainWindow, cell: Rect) {
        if cell.release_in_place {
            dispatch(
                app,
                WindowEvent::PointerReleased {
                    position: cell.aim(),
                    button: PointerEventButton::Left,
                },
            );
        }
        dispatch(app, WindowEvent::PointerMoved { position: PARKED });
        dispatch(
            app,
            WindowEvent::PointerReleased {
                position: PARKED,
                button: PointerEventButton::Left,
            },
        );
        dispatch(app, WindowEvent::PointerExited);
        let escape = SharedString::from(Key::Escape);
        dispatch(app, WindowEvent::KeyPressed { text: escape.clone() });
        dispatch(app, WindowEvent::KeyReleased { text: escape });
    }

    fn blit(&mut self, shot: &RgbaImage, rect: Rect, scale: f32) {
        let Some(canvas) = self.canvas.as_mut() else { return };
        let left = ((rect.x - BLIT_MARGIN) * scale).max(0.0) as u32;
        let top = (rect.y * scale).max(0.0) as u32;
        let right = (((rect.x + rect.width + BLIT_MARGIN) * scale) as u32).min(shot.width());
        let bottom = (((rect.y + rect.height) * scale) as u32).min(shot.height());
        if right > left && bottom > top {
            let part = shot.view(left, top, right - left, bottom - top).to_image();
            canvas
                .copy_from(&part, left, top)
                .expect("cell lies inside the picture");
        }
    }

    /// Advances the page; true once its picture is saved.
    pub fn poll(&mut self, app: &MainWindow, directory: &Path, name: &str) -> bool {
        let scale = app.window().scale_factor();
        match &mut self.phase {
            Phase::Settling(since) => {
                if since.elapsed() < SETTLE {
                    return false;
                }
                match snapshot(app) {
                    Ok(image) => self.canvas = Some(image),
                    Err(error) => {
                        error!("screenshot {name} failed: {error}");
                        return true;
                    }
                }
                self.probes = self.plan();
                self.phase = Phase::Probing { index: 0, acted: None };
            }
            Phase::Probing { index, acted } => {
                let Some(probe) = self.probes.get(*index) else {
                    return self.finish(directory, name);
                };
                let Some(since) = *acted else {
                    Self::act(app, probe);
                    *acted = Some(Instant::now());
                    return false;
                };
                let rect = probe.rect;
                if since.elapsed() < rect.hold {
                    return false;
                }
                let shot = snapshot(app);
                *index += 1;
                *acted = None;
                Self::release(app, rect);
                match shot {
                    Ok(shot) => self.blit(&shot, rect, scale),
                    Err(error) => error!("screenshot {name}: cell failed: {error}"),
                }
            }
        }
        false
    }

    fn finish(&mut self, directory: &Path, name: &str) -> bool {
        match self.canvas.take() {
            Some(canvas) => match canvas.save(directory.join(format!("{name}.png"))) {
                Ok(()) => info!("screenshot {name} ({} cells posed)", self.probes.len()),
                Err(error) => error!("screenshot {name} failed: {error}"),
            },
            None => error!("screenshot {name} failed: no picture"),
        }
        true
    }
}
