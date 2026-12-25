//! The record of every managed window: its place on the Field, metadata and
//! focus history.
//!
//! This is only the model. `session` acts on it; nothing here may depend on
//! `session`.

use std::collections::{HashMap, HashSet};

use halley_core::field::{Field, Vec2, WindowId};
use halley_core::workspace::WorkspaceNumber;
use smithay::desktop::{Space, Window};
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::utils::{Logical, Point, Rectangle};
use smithay::wayland::compositor::with_states;
use smithay::wayland::seat::WaylandFocus;
use smithay::wayland::shell::xdg::XdgToplevelSurfaceData;

#[derive(Clone)]
pub struct WindowRecord {
    pub id: WindowId,
    pub window: Window,
    pub surface: WlSurface,
    pub output: String,
    pub geometry: Rectangle<i32, Logical>,
    pub attached: bool,
    pub title: String,
    pub app_id: Option<String>,
    /// Set while the window's workspace is not showing.
    pub parked: Option<Parked>,
    /// The app asked for attention and the window was not focused since.
    pub urgent: bool,
    /// The user waved its icon away. Asking again brings that back.
    pub waved: bool,
    /// Set while the user carries the window. It is parked meanwhile, whatever
    /// workspace is showing.
    pub carried: Option<Carried>,
    /// Set on a main window the user brought here, for as long as it can go
    /// back.
    pub brought: Option<Brought>,
    /// Where the window goes back to when its unplugged monitor returns.
    pub home: Option<Home>,
    /// Set while the window is hidden behind the tiles of its workspace.
    pub behind: Option<Behind>,
    /// Set while the pinned windows of its monitor are hidden.
    pub tucked: bool,
}

/// A window under the tiles. Focusing it brings it out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Behind {
    /// Position in the order windows went there.
    pub order: u64,
    /// The user put it there, rather than turning tiling on.
    pub by_hand: bool,
    /// Whether it gets a tile when it comes back, if there is room.
    pub tiles: bool,
}

impl WindowRecord {
    /// Whether the window is mapped and on a workspace that is showing.
    pub fn shown(&self) -> bool {
        self.attached && self.parked.is_none()
    }

    /// Whether it is also neither behind the tiles nor hidden with the pins.
    pub fn in_sight(&self) -> bool {
        self.shown() && self.behind.is_none() && !self.tucked
    }
}

/// A window whose workspace is not showing. While it is parked its place is
/// `WindowRecord::geometry`, since it is not in the `Space`.
#[derive(Clone, Copy, Debug)]
pub struct Parked {
    pub workspace: WorkspaceNumber,
    /// Stacking position to come back to.
    pub stack_index: usize,
    /// Presentation the app or a taskbar asked for meanwhile, applied when the
    /// workspace shows.
    pub wants: PresentationWants,
}

/// A window the user picked up to put down somewhere else. Its record's
/// `output` is the monitor it was last on, which is not where it is shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Carried {
    /// The main window it is carried with: itself, or the one it is a dialog
    /// of. They are picked up and put down together.
    pub unit: WindowId,
    /// Position in the order things were picked up.
    pub order: u64,
    pub origin: Origin,
}

/// Where a carried window was picked up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Origin {
    pub output: String,
    pub workspace: WorkspaceNumber,
    /// From its monitor's top-left corner in the Field.
    pub location: Point<i32, Logical>,
    pub maximized: bool,
    pub fullscreen: bool,
    /// It was behind the tiles there.
    pub behind: Option<Behind>,
}

/// A window the user brought from somewhere else.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Brought {
    /// Position in the order things were brought.
    pub order: u64,
    /// Where it and its dialogs came from.
    pub members: Vec<(WindowId, Carried)>,
    /// Where it came down. It forgets the rest once it is moved away from here.
    pub landed: Landed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Landed {
    pub output: String,
    pub workspace: WorkspaceNumber,
    /// From its monitor's top-left corner in the Field.
    pub location: Point<i32, Logical>,
}

/// A fullscreen change asked for while a window was parked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FullscreenWant {
    pub entering: bool,
    /// The app asked, rather than a taskbar or a window rule. Apps own their
    /// fullscreen differently.
    pub by_client: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PresentationWants {
    pub fullscreen: Option<FullscreenWant>,
    pub maximized: Option<bool>,
}

/// The monitor and workspace a window was on before its monitor went away.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Home {
    pub output: String,
    pub workspace: WorkspaceNumber,
    /// The monitor it was moved to. A window moved elsewhere since stays.
    pub fallback: String,
}

#[derive(Default)]
pub struct WindowRecords {
    field: Field,
    records: HashMap<WindowId, WindowRecord>,
    by_surface: HashMap<WlSurface, WindowId>,
    focused: Option<WindowId>,
    last_focus_ms: HashMap<WindowId, u64>,
}

impl WindowRecords {
    pub(crate) fn translate_output(&mut self, output: &str, delta: Point<i32, Logical>) {
        let ids = self
            .records
            .values()
            .filter(|record| record.output == output)
            .map(|record| record.id)
            .collect::<HashSet<_>>();
        let shift = Vec2 {
            x: delta.x as f32,
            y: delta.y as f32,
        };
        for id in ids {
            if let Some(record) = self.records.get_mut(&id) {
                record.geometry.loc += delta;
            }
            if let Some(field_window) = self.field.window_mut(id) {
                field_window.pos.x += shift.x;
                field_window.pos.y += shift.y;
            }
        }
    }

    pub fn new() -> Self {
        Self {
            field: Field::new(),
            records: HashMap::new(),
            by_surface: HashMap::new(),
            focused: None,
            last_focus_ms: HashMap::new(),
        }
    }

    /// The spatial model every window lives on. Read it freely; change window
    /// state through `WindowRecords` methods where one exists.
    pub fn field(&self) -> &Field {
        &self.field
    }

    /// Change windows on the shared Field, such as their pin and detach flags.
    pub fn field_mut(&mut self) -> &mut Field {
        &mut self.field
    }

    pub fn register_mapped(&mut self, space: &Space<Window>, surface: &WlSurface) {
        let Some(window) = space
            .elements()
            .find(|window| {
                window
                    .wl_surface()
                    .is_some_and(|candidate| candidate.as_ref() == surface)
            })
            .cloned()
        else {
            return;
        };
        if crate::xwayland::is_override_redirect(&window) {
            return;
        }
        let Some(geometry) = space.element_geometry(&window) else {
            return;
        };
        let output = crate::wayland::window_output_name(&window).unwrap_or_default();
        let (title, app_id) = metadata(&window);
        if let Some(id) = self.by_surface.get(surface).copied() {
            if let Some(record) = self.records.get_mut(&id) {
                record.window = window;
                record.output = output;
                record.geometry = geometry;
                record.attached = true;
                record.title = title.clone();
                record.app_id = app_id;
            }
            let _ = self.field.set_detached(id, false);
            if let Some(field_window) = self.field.window_mut(id) {
                field_window.label = title;
                field_window.pos = rect_center(geometry);
                field_window.intrinsic_size = vec_size(geometry);
            }
            return;
        }

        let id = self
            .field
            .spawn_surface(title.clone(), rect_center(geometry), vec_size(geometry));
        self.by_surface.insert(surface.clone(), id);
        self.records.insert(
            id,
            WindowRecord {
                id,
                window,
                surface: surface.clone(),
                output,
                geometry,
                attached: true,
                title,
                app_id,
                parked: None,
                urgent: false,
                waved: false,
                carried: None,
                brought: None,
                home: None,
                behind: None,
                tucked: false,
            },
        );
    }

    pub fn sync_from_space(&mut self, space: &Space<Window>) {
        let ids = self.records.keys().copied().collect::<Vec<_>>();
        for id in ids {
            let Some(record) = self.records.get_mut(&id) else {
                continue;
            };
            if !record.attached {
                continue;
            }
            let (title, app_id) = metadata(&record.window);
            record.title = title.clone();
            record.app_id = app_id;
            if let Some(field_window) = self.field.window_mut(id) {
                field_window.label = title;
            }
            let Some(geometry) = space.element_geometry(&record.window) else {
                continue;
            };
            record.geometry = geometry;
            record.output = crate::wayland::window_output_name(&record.window).unwrap_or_default();
            if let Some(field_window) = self.field.window_mut(id) {
                field_window.pos = rect_center(geometry);
                field_window.intrinsic_size = vec_size(geometry);
            }
        }
    }

    /// XWayland can replace a window's wl_surface when its X11 frame is
    /// restored. The managed X11 window and its record are still the same.
    pub(crate) fn reassociate_window_surface(
        &mut self,
        window: &Window,
        surface: &WlSurface,
    ) -> Option<WlSurface> {
        let record = self
            .records
            .values_mut()
            .find(|record| &record.window == window)?;
        if record.surface == *surface {
            return None;
        }
        let previous = std::mem::replace(&mut record.surface, surface.clone());
        self.by_surface.remove(&previous);
        self.by_surface.insert(surface.clone(), record.id);
        Some(previous)
    }

    /// Take a window out of view along with its workspace. Its last focus time
    /// stays, so the workspace gives focus back to it when it shows again.
    pub(crate) fn park(&mut self, id: WindowId, parked: Parked) {
        let Some(record) = self.records.get_mut(&id) else {
            return;
        };
        record.parked = Some(parked);
        let _ = self.field.set_hidden(id, true);
        if self.focused == Some(id) {
            self.focused = None;
        }
    }

    /// Bring a window back into view with its workspace.
    pub(crate) fn unpark(&mut self, id: WindowId) -> Option<Parked> {
        let record = self.records.get_mut(&id)?;
        let parked = record.parked.take()?;
        record.carried = None;
        let _ = self.field.set_hidden(id, false);
        Some(parked)
    }

    /// Put a window that is not in the `Space` somewhere else.
    pub(crate) fn place_offstage(
        &mut self,
        id: WindowId,
        output: &str,
        location: Point<i32, Logical>,
    ) {
        let Some(record) = self.records.get_mut(&id) else {
            return;
        };
        let delta = location - record.geometry.loc;
        record.output = output.to_string();
        record.geometry.loc = location;
        if let Some(field_window) = self.field.window_mut(id) {
            field_window.pos.x += delta.x as f32;
            field_window.pos.y += delta.y as f32;
        }
    }

    pub fn mark_detached(&mut self, surface: &WlSurface) {
        let Some(id) = self.by_surface.get(surface).copied() else {
            return;
        };
        if let Some(record) = self.records.get_mut(&id) {
            record.attached = false;
        }
        let _ = self.field.set_detached(id, true);
        if self.focused == Some(id) {
            self.focused = None;
        }
    }

    pub fn remove_surface(&mut self, surface: &WlSurface) -> Option<WindowRecord> {
        let id = self.by_surface.remove(surface)?;
        self.last_focus_ms.remove(&id);
        if self.focused == Some(id) {
            self.focused = None;
        }
        self.field.remove(id);
        self.records.remove(&id)
    }

    pub fn id_for_surface(&self, surface: &WlSurface) -> Option<WindowId> {
        self.by_surface.get(surface).copied()
    }

    pub fn focused(&self) -> Option<WindowId> {
        self.focused.filter(|id| {
            self.records
                .get(id)
                .is_some_and(|record| record.shown() && self.field.is_visible(*id))
        })
    }

    pub fn focused_on_output(&self, output: &str) -> Option<WindowId> {
        self.focused()
            .filter(|id| {
                self.records
                    .get(id)
                    .is_some_and(|record| record.output == output && record.in_sight())
            })
            .or_else(|| {
                self.last_focus_ms
                    .iter()
                    .filter_map(|(id, focused_at)| {
                        self.records
                            .get(id)
                            .filter(|record| {
                                record.in_sight()
                                    && record.output == output
                                    && self.field.is_visible(*id)
                            })
                            .map(|_| (*focused_at, id.as_u64(), *id))
                    })
                    .max_by_key(|(focused_at, stable_id, _)| (*focused_at, *stable_id))
                    .map(|(_, _, id)| id)
            })
    }

    pub fn last_focus_ms(&self) -> &HashMap<WindowId, u64> {
        &self.last_focus_ms
    }

    pub fn focus(&mut self, id: Option<WindowId>, now_ms: u64) -> bool {
        let next = id.filter(|id| {
            self.records
                .get(id)
                .is_some_and(|record| record.shown() && self.field.is_visible(*id))
        });
        if self.focused == next {
            return false;
        }
        self.focused = next;
        if let Some(id) = next {
            self.last_focus_ms.insert(id, now_ms);
        }
        true
    }

    pub fn focus_surface(&mut self, surface: &WlSurface, now_ms: u64) -> bool {
        self.focus(self.id_for_surface(surface), now_ms)
    }

    pub fn record(&self, id: WindowId) -> Option<&WindowRecord> {
        self.records.get(&id)
    }

    pub fn record_mut(&mut self, id: WindowId) -> Option<&mut WindowRecord> {
        self.records.get_mut(&id)
    }

    pub fn records(&self) -> impl Iterator<Item = &WindowRecord> {
        self.records.values()
    }

    pub fn records_mut(&mut self) -> impl Iterator<Item = &mut WindowRecord> {
        self.records.values_mut()
    }
}

fn metadata(window: &Window) -> (String, Option<String>) {
    if let Some(toplevel) = window.toplevel() {
        return with_states(toplevel.wl_surface(), |states| {
            states
                .data_map
                .get::<XdgToplevelSurfaceData>()
                .and_then(|data| data.lock().ok())
                .map(|data| {
                    let app_id = data.app_id.clone();
                    let title = data
                        .title
                        .clone()
                        .or_else(|| app_id.clone())
                        .unwrap_or_else(|| "Untitled".to_string());
                    (title, app_id)
                })
                .unwrap_or_else(|| ("Untitled".to_string(), None))
        });
    }
    if let Some((title, class)) = crate::xwayland::metadata(window) {
        let app_id = (!class.is_empty()).then_some(class);
        return (
            if title.is_empty() {
                app_id.clone().unwrap_or_else(|| "Untitled".to_string())
            } else {
                title
            },
            app_id,
        );
    }
    ("Untitled".to_string(), None)
}

fn rect_center(rect: Rectangle<i32, Logical>) -> Vec2 {
    Vec2 {
        x: rect.loc.x as f32 + rect.size.w as f32 / 2.0,
        y: rect.loc.y as f32 + rect.size.h as f32 / 2.0,
    }
}

fn vec_size(rect: Rectangle<i32, Logical>) -> Vec2 {
    Vec2 {
        x: rect.size.w.max(1) as f32,
        y: rect.size.h.max(1) as f32,
    }
}
