//! The app window's size and fullscreen, remembered from one run to the next (desktop only: a phone's window is the
//! whole screen).
//!
//! They are kept in `window.toml` in the config dir, apart from `lumen.toml`, so nothing in it can stop the settings
//! from loading. Sizes are in logical points, so a window keeps its apparent size on a screen of another scale. The
//! position is not kept: Wayland tells no window its own.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use winit::dpi::{LogicalSize, PhysicalSize};
use winit::error::OsError;
use winit::event_loop::ActiveEventLoop;
use winit::window::{Fullscreen, Window, WindowAttributes};

use super::LumenApp;

const FILE: &str = "window.toml";

/// The size of a window with none remembered.
const FIRST_SIZE: PhysicalSize<u32> = PhysicalSize::new(1280, 800);

/// Smaller than this, a size is no window a person left (a minimized one, a broken file).
const SMALLEST: (u32, u32) = (200, 150);
/// Nor is one larger than this, the widest texture most GPUs draw.
const LARGEST: u32 = 16384;

/// macOS: whether to open the window in its ordinary size first and make it fullscreen once it is in use, as a person
/// would. winit opens a window that is fullscreen from the start at the screen's size, and leaving fullscreen would go
/// back to that; and one made fullscreen in the same moment it opens did not leave it by the Key combo (B116).
const FULLSCREEN_ONCE_OPEN: bool = cfg!(target_os = "macos");

/// How the window was left.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowState {
    /// Width and height in logical points when neither fullscreen nor maximized; `None` when never seen so.
    pub size: Option<(u32, u32)>,
    pub fullscreen: bool,
    /// Windows and macOS. On Linux the window manager decides, and a maximized window's size is kept as it is.
    pub maximized: bool,
}

fn sane((width, height): (u32, u32)) -> bool {
    (SMALLEST.0..=LARGEST).contains(&width) && (SMALLEST.1..=LARGEST).contains(&height)
}

impl WindowState {
    /// Reads `window.toml` in the config dir `dir`. A missing or broken file gives the defaults, and a nonsense size
    /// is left out.
    pub fn load(dir: &Path) -> WindowState {
        let mut state: WindowState = std::fs::read_to_string(dir.join(FILE))
            .ok()
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default();
        state.size = state.size.filter(|size| sane(*size));
        state
    }

    /// Writes `window.toml`, through a temporary file.
    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        let text = toml::to_string(self).map_err(std::io::Error::other)?;
        std::fs::create_dir_all(dir)?;
        let tmp = dir.join(format!("{FILE}.tmp"));
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, dir.join(FILE))
    }

    /// The window as it is now, `size` in pixels. A fullscreen or maximized window leaves the remembered size alone:
    /// it is the one to go back to. A minimized window (no size) changes nothing.
    pub fn seen(&mut self, size: (u32, u32), scale: f64, fullscreen: bool, maximized: bool) {
        let logical = PhysicalSize::new(size.0, size.1).to_logical::<u32>(scale);
        let size = (logical.width, logical.height);
        if !sane(size) {
            return;
        }
        self.fullscreen = fullscreen;
        // A maximized window that goes fullscreen is maximized again when it leaves it.
        if !fullscreen {
            self.maximized = maximized;
            if !maximized {
                self.size = Some(size);
            }
        }
    }

    /// The size to open at, no larger than `screen` (the largest one now, in logical points): the window may have
    /// been left on a larger screen.
    pub fn opening_size(&self, screen: Option<(u32, u32)>) -> Option<(u32, u32)> {
        let (width, height) = self.size?;
        Some(match screen.filter(|screen| sane(*screen)) {
            Some(screen) => (width.min(screen.0), height.min(screen.1)),
            None => (width, height),
        })
    }
}

/// The state of the open window, and where it is saved.
pub(super) struct WindowMemory {
    dir: PathBuf,
    state: WindowState,
    /// The window opened in its ordinary size and is still to become fullscreen (`FULLSCREEN_ONCE_OPEN`).
    fullscreen_next: bool,
}

impl WindowMemory {
    /// `None` on phones.
    pub(super) fn open(dir: &Path) -> Option<WindowMemory> {
        if cfg!(any(target_os = "ios", target_os = "android")) {
            return None;
        }
        let state = WindowState::load(dir);
        Some(WindowMemory {
            dir: dir.to_path_buf(),
            state,
            fullscreen_next: FULLSCREEN_ONCE_OPEN && state.fullscreen,
        })
    }

    fn see(&mut self, window: &Window) {
        let size = window.inner_size();
        let maximized = !cfg!(target_os = "linux") && window.is_maximized();
        let fullscreen = self.fullscreen_next || window.fullscreen().is_some();
        self.state.seen(
            (size.width, size.height),
            window.scale_factor(),
            fullscreen,
            maximized,
        );
    }
}

/// The largest width and height among the screens, in logical points.
fn largest_screen(event_loop: &ActiveEventLoop) -> Option<(u32, u32)> {
    event_loop
        .available_monitors()
        .map(|m| m.size().to_logical::<u32>(m.scale_factor()))
        .map(|size| (size.width, size.height))
        .reduce(|a, b| (a.0.max(b.0), a.1.max(b.1)))
}

impl LumenApp {
    /// Opens a desktop window with the size and fullscreen the last run left.
    pub(super) fn open_as_left(
        &self,
        event_loop: &ActiveEventLoop,
        attrs: WindowAttributes,
    ) -> Result<Window, OsError> {
        let state = self
            .window_memory
            .as_ref()
            .map(|m| m.state)
            .unwrap_or_default();
        let attrs = match state.opening_size(largest_screen(event_loop)) {
            Some((width, height)) => attrs.with_inner_size(LogicalSize::new(width, height)),
            None => attrs.with_inner_size(FIRST_SIZE),
        };
        let fullscreen = state.fullscreen && !FULLSCREEN_ONCE_OPEN;
        event_loop.create_window(
            attrs
                .with_maximized(state.maximized)
                .with_fullscreen(fullscreen.then_some(Fullscreen::Borderless(None))),
        )
    }

    /// Makes a window that opened in its ordinary size fullscreen, as it was left, once it has the focus. For
    /// `about_to_wait`: the window has drawn by then.
    pub(super) fn fullscreen_once_open(&mut self) {
        if let (Some(memory), Some(w)) = (&mut self.window_memory, &self.win)
            && memory.fullscreen_next
            && w.window.has_focus()
        {
            tracing::debug!("fullscreen, as the window was left");
            w.window.set_fullscreen(Some(Fullscreen::Borderless(None)));
            memory.fullscreen_next = false;
        }
    }

    /// The window has a new size: remember it, for the size a fullscreen window goes back to.
    pub(super) fn see_window(&mut self) {
        if let (Some(memory), Some(w)) = (&mut self.window_memory, &self.win) {
            memory.see(&w.window);
        }
    }

    /// lumen closes: saves how the window is now. Only the first call saves: both the close and the event loop's
    /// exit call it.
    pub(super) fn save_window_state(&mut self) {
        self.see_window();
        // With no window (it could not open) there is nothing new to save.
        if self.win.is_some()
            && let Some(memory) = self.window_memory.take()
            && let Err(e) = memory.state.save(&memory.dir)
        {
            tracing::warn!("could not save the window's size: {e}");
        }
    }
}
