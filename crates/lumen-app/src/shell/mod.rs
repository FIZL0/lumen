//! The app shell, one for every platform: winit for the window and input, wgpu for drawing, egui for the
//! screens and overlays. Screens: the Host list, pairing (the PIN shown big), connecting, and the Stream.
//!
//! The desktop `lumen` binary calls [`run`]; phones start in [`mobile`] (`android_main` on Android,
//! `lumen_main` on iOS), which build the same event loop with the platform's own pieces.
//!
//! The Stream follows option A of docs/ux.md (the pick is still open; F19 builds the chosen option): nothing is
//! drawn over the desktop except the stats overlay when turned on, the Key combo cheat sheet while the prefix is
//! held, and, at the first Stream only, a hint that names the prefix.
//!
//! This file holds the app's state; what it does is in a file per area: [`app_events`] (winit's callbacks),
//! [`host_list`], [`stream`], [`portrait_mode`], [`frames`], [`draw`], [`stream_input`], [`input_grab`],
//! [`actions`], [`phone_keys`] and [`clipboard_sync`].

pub mod actions;
mod app_events;
mod app_list;
mod clipboard_sync;
mod draw;
mod field_keys;
mod frames;
#[cfg(target_os = "android")]
mod game_activity;
mod gpu;
mod home_indicator;
mod host_list;
mod input_grab;
/// The UI lab's side of the shell (`lumen --lab`, [`run_lab`]).
#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub mod lab_window;
/// Public for tests/keep_awake.rs only.
#[doc(hidden)]
pub mod keep_awake;
/// Public for tests/command_key.rs only.
#[doc(hidden)]
pub mod keys;
/// Public for tests/local_cursor.rs only.
#[doc(hidden)]
pub mod local_cursor;
/// Public for tests/host_look_again.rs only.
#[doc(hidden)]
pub mod look_again;
pub mod mobile;
/// Public for tests/lab.rs only.
#[doc(hidden)]
pub mod net_runtime;
mod phone_keys;
mod portrait_mode;
pub(crate) mod safe_area;
mod stream;
mod stream_input;
/// Public for tests/android_back.rs only.
#[doc(hidden)]
pub mod system_back;
mod idle_wait;
mod user_events;
mod window_events;
mod window_icon;
mod window_open;
/// Public for tests/window_state.rs only.
#[doc(hidden)]
pub mod window_state;
pub mod touch;
pub mod pacing;
mod screen_time;
mod overlay {
    pub mod combo_sheet;
    pub mod edge_menu;
    pub mod end_confirm;
    pub mod extra_keys;
    pub mod hint;
    pub mod hud;
    #[cfg(test)]
    mod pictures;
    pub mod stats;
}
mod paired;
pub mod redraw;
/// Public for tests/draw_pacing.rs only.
#[doc(hidden)]
pub mod refresh_rate;
mod soft_keys;
mod status_bar;
/// Public for tests/focus_release.rs only.
#[doc(hidden)]
pub mod stream_focus;
mod system_theme;
#[cfg(target_os = "ios")]
mod window_controls;
mod x11_motion;
pub(crate) mod ui {
    pub mod connecting;
    pub mod host_combos;
    pub mod hosts;
    pub mod look;
    pub mod pair;
    pub mod settings;
    // Also behind `phone_shots`, the phone layout check's way in; its other helpers serve the unit tests.
    #[cfg_attr(not(test), allow(dead_code))]
    pub mod shots;
    pub mod transition;
}
/// Public for tests/transitions.rs only.
#[doc(hidden)]
pub use ui::{connecting, transition};
#[doc(hidden)]
pub mod phone_shots;

use std::sync::{Arc, OnceLock};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use lumen_input::{ComboEngine, InputConfig};
use lumen_proto::discover::DiscoveredHost;
use lumen_proto::displays::HostDisplay;
use lumen_proto::http::App;
use lumen_proto::input as proto_input;
use winit::event_loop::{EventLoop, EventLoopBuilder, EventLoopProxy};
use winit::keyboard::ModifiersState;
use winit::window::Window;

use crate::background::Background;
use crate::clipboard::ClipboardSync;
use crate::config::{AppConfig, ConfigStore, SavedHost};
use crate::grab::{GrabBackend, SystemKeyGrab};
use crate::grab_mouse::GrabMouse;
use crate::host_displays::HostDisplays;
use crate::hosts::{self, Connected, HostRow};
use crate::keymap::HostKeyboard;
use crate::launch_or_resume::HostApp;
use crate::leave::Leave;
use crate::permissions::Refused;
use crate::portrait::{OrientationWatch, PortraitChoice, PortraitNotice};
use crate::resolution::{Limits, ResizeTracker};
use crate::server_commands::HostCommands;
use crate::session::{Session, SessionEvent, StreamRestarts};
use crate::slow_link::SlowLink;
use crate::stats::{StatsLevel, StatusNotice, StreamStats};

use clipboard_sync::{ClipboardQueue, ClipboardReply};
use frames::FrameSlot;
use gpu::Gpu;
use ui::connecting::Connect;
use ui::hosts::HostsScreen;

/// What the background work tells the window. The big variants come once per pairing or connection; the
/// frequent one (`Frame`) is small.
#[allow(clippy::large_enum_variant)]
enum UserEvent {
    /// A new decoded frame is in the frame slot.
    Frame,
    /// An event of the Stream with this generation.
    Session(u64, Box<SessionEvent>),
    /// The decoder that decodes the frames of the Stream with this generation (first frame, then each change).
    DecodedBy(u64, &'static str),
    Discovered(Vec<DiscoveredHost>),
    /// The wait before the next look for Hosts is over ([`look_again`]).
    LookAgain,
    /// This PIN can be typed on the Host now, which answers at this address: a first pairing's client certificate
    /// is made, and the address is found.
    PinReady(String, String),
    Paired(Result<SavedHost, String>),
    /// The connect with this generation reached its Host, or did not.
    Connected(u64, Result<(Connected, App), hosts::ConnectError>),
    /// Wake was sent to the Host with this `uniqueid` and name: how many packets went out, or why none did.
    Woke(String, String, Result<usize, String>),
    /// The app titles the Host with this `uniqueid` lists, for Host details' App row ([`app_list`]).
    Apps(String, Result<Vec<String>, String>),
    /// The phone's soft keyboard typed something (`about_to_wait` takes it).
    SoftKeys,
    /// The system-key grab took keys outside winit (Windows hook, macOS tap): collect them.
    GrabKeys,
    /// The Host's display list, asked for by the next display Key combo during the Stream with this generation;
    /// `Ok(None)` when the Host has no display list.
    Displays(u64, Result<Option<Vec<HostDisplay>>, String>),
    /// The Host clipboard's reply to a clipboard sync request.
    Clipboard(ClipboardReply),
    /// iOS: the phone changed between light and dark ([`system_theme`]).
    SystemTheme,
    /// A redraw asked for while a frame was drawn ([`redraw::RedrawLater`]).
    Redraw,
    /// A redraw of the Stream is held ([`pacing`]): wakes `about_to_wait`, which sets its time.
    Held,
    /// X11, while the pointer is locked: a relative mouse move read by [`x11_motion::RawMotion`].
    RawMotion(i32, i32),
    /// The UI lab: a fake Host's state changed, or a prompt was filed; the Lab window draws again.
    #[cfg_attr(any(target_os = "ios", target_os = "android"), allow(dead_code))]
    Lab,
}

struct Streaming {
    host_name: String,
    connected: Connected,
    app: App,
    /// The app that ran on the Host in the last session, or before the first one runs, by the connect-time
    /// serverinfo, else `app`; `None` when not known. [`Streaming::running_app`] asks the session first.
    running: Option<HostApp>,
    session: Option<Session>,
    generation: u64,
    size: (u32, u32),
    started: bool,
    /// Set the Stream up again at this size once the running one has ended (after a window resize).
    restart_at: Option<(u32, u32)>,
    /// The person left it (End Stream or Disconnect), and its session is still ending.
    leaving: Option<Leave>,
    /// The times the Host dropped this Stream for a busy computer and lumen started it again.
    restarts: StreamRestarts,
    /// Portrait mode for this Stream (the setting at the start, then its Key combo).
    portrait: PortraitChoice,
    /// The Host's displays, and the one picked with the next display Key combo.
    displays: HostDisplays,
    /// The Host's display list from before the Stream started, once it came.
    displays_before: Arc<OnceLock<Vec<HostDisplay>>>,
    stats: Option<StreamStats>,
    /// How much the stats overlay shows; its Key combo steps it.
    stats_level: StatsLevel,
    /// The bitrate asked of the Host for this Stream, for the full stats overlay.
    bitrate_kbps: u32,
    /// Lowers it when the link is too slow for it.
    slow_link: SlowLink,
    /// Size, codec and decoder of the started Stream, for the full stats overlay; empty until it starts.
    codec_text: String,
    engine: ComboEngine,
    keyboard: HostKeyboard,
    /// The buttons of a mouse the Host holds.
    mouse: stream_focus::HostMouse,
    /// The mouse wheel's and touchpad's scrolling, with what is not yet a whole wheel unit.
    scroll: crate::scroll::Scroll,
    /// Since when the prefix (and nothing else) is held, for the cheat sheet.
    prefix_since: Option<Instant>,
    /// The cheat sheet was drawn in the last redraw.
    sheet_visible: bool,
    /// Until when the one-time hint naming the prefix shows (the first Stream only; `overlay::hint`).
    hint_until: Option<Instant>,
    /// Why the Stream started again (a busy-computer drop), kept on screen a while after the picture is back.
    notice: Option<StatusNotice>,
    /// Why Portrait mode has no tall desktop on this Host; shown when no `notice` is.
    portrait_notice: PortraitNotice,
    /// How to get the new shape when a resize kept the Host's app and its Virtual display; said once a Stream, as
    /// the Portrait notice is.
    shape_notice: PortraitNotice,
    /// What the Host refuses this Client (nothing on Sunshine).
    refused: Refused,
    /// Says so once a Stream, timed as the Portrait notice is; shown when no other notice is.
    refused_notice: PortraitNotice,
    /// Phones: the soft keyboard toggle and the extra-keys row.
    soft_keys: soft_keys::SoftKeys,
    status: String,
    /// Phones: touch as trackpad, moving the Host's pointer.
    trackpad: touch::TouchTrackpad,
    /// Phones: the edge menu (a swipe in from the left edge) is open; touches are for it, not the Host.
    edge_menu: bool,
    /// Phones: End Stream in the edge menu asks "End the Stream?" first; while it asks, `edge_menu` stays true
    /// (touches are for lumen) and the popup shows instead of the menu.
    end_confirm: overlay::end_confirm::EndConfirm,
    /// Clipboard sync with an Apollo Host (none for Sunshine or with the setting off).
    clipboard: ClipboardSync,
    /// Its Host clipboard requests, made in order by [`LumenApp::clipboard_worker`].
    clipboard_queue: ClipboardQueue,
    /// Apollo's Host commands (none for Sunshine): the cheat sheet and the edge menu list them.
    host_commands: HostCommands,
}

enum Screen {
    Hosts,
    Pairing {
        host: String,
        /// The address being paired with (a one-time PIN pairing starts again on it).
        address: String,
        /// The PIN lumen chose; `None` while pairing with Apollo's one-time PIN.
        pin: Option<String>,
        /// The PIN shows: false while a first pairing makes lumen's client certificate, and while lumen looks for
        /// the address the Host answers on.
        pin_ready: bool,
        task: tokio::task::JoinHandle<()>,
    },
    /// Asking the Host for its Stream; [`LumenApp::connect`] has the rest.
    Connecting,
    Stream(Box<Streaming>),
}

struct Window_ {
    window: Arc<Window>,
    gpu: Gpu,
    egui: egui_winit::State,
    /// iPhone: the home indicator, dimmed during a Stream, where the first swipe up is the Stream's.
    home_indicator: home_indicator::HomeIndicator,
    /// Android: the status bar, hidden during a Stream on a phone held sideways.
    status_bar: status_bar::StatusBar,
    /// iPhone: the screen's top refresh rate, asked for while something moves.
    refresh_rate: refresh_rate::RefreshRate,
}

struct LumenApp {
    runtime: net_runtime::NetRuntime,
    proxy: EventLoopProxy<UserEvent>,
    store: ConfigStore,
    config: AppConfig,
    input: InputConfig,
    discovered: Vec<DiscoveredHost>,
    rows: Vec<HostRow>,
    hosts_screen: HostsScreen,
    screen: Screen,
    /// The connect the person asked for, over whatever `screen` is until the Stream's first picture shows.
    connect: Option<Connect>,
    /// A Stream cancelled before its first picture that is still ending: its generation and its Host's key. The
    /// next connect to that Host waits for it, or the old Stream's end would take the new one with it.
    closing: Option<(u64, String)>,
    win: Option<Window_>,
    /// The window's size and fullscreen, saved for the next run; `None` on phones, in the UI lab and once saved.
    window_memory: Option<window_state::WindowMemory>,
    /// Android: the window's GPU side, kept with no surface while the app is in the background, so the window
    /// that comes back draws with the same egui textures and Stream picture (B74).
    kept_gpu: Option<Gpu>,
    egui_ctx: egui::Context,
    slot: Arc<FrameSlot>,
    resize: ResizeTracker,
    /// Phones: when a turn of the device needs a Stream of the other shape.
    orientation_watch: OrientationWatch,
    generation: u64,
    modifiers: ModifiersState,
    /// Input grab, and whether it locks the pointer.
    grab_mouse: GrabMouse,
    /// Hides the local cursor over the Host's picture.
    local_cursor: local_cursor::LocalCursor,
    /// X11, while the pointer is locked: relative mouse moves read on lumen's own X connection, which come once where
    /// winit's come twice ([`x11_motion`]). `None` elsewhere, and winit's `MouseMotion` is used.
    raw_motion: Option<x11_motion::RawMotion>,
    /// The system-key grab for the window, made at the first input grab; dropped before the window goes.
    system_grab: Option<SystemKeyGrab<Box<dyn GrabBackend>>>,
    /// The Client's screen stays awake while a Stream shows; given back before the window goes.
    keep_awake: keep_awake::KeepAwake<keep_awake::Hold>,
    /// A saved Host to connect to as soon as the window is open (`lumen connect <host>`).
    connect_on_start: Option<String>,
    /// iOS: the soft keyboard for lumen's own text fields (the Address field), outside a Stream.
    field_keys: field_keys::FieldKeyboard,
    /// Redraws asked for while a frame is drawn, asked for again after it (iOS drops them otherwise).
    redraw_later: redraw::RedrawLater,
    /// Looks for Hosts again when the app is in the front again (B31: after iOS's Local Network prompt), and after
    /// a lost Stream until its Host is back (B45).
    look_again: look_again::LookAgain,
    /// iOS: whether lumen is in the back, for its Stream on the way back (B71).
    background: Background,
    /// The UI lab (`lumen --lab`): its fake Hosts and its window.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    lab: Option<Box<lab_window::LabShell>>,
}

/// The UI lab shows the phone layout on a desktop ([`lab_window`]).
static PHONE_LAYOUT: AtomicBool = AtomicBool::new(false);

/// Whether the app is laid out and behaves as on a phone: on phones, and in the UI lab's phone layout.
pub(crate) fn phone_layout() -> bool {
    #[cfg(test)]
    if PHONE_LAYOUT_IN_TEST.get() {
        return true;
    }
    soft_keys::PHONE || PHONE_LAYOUT.load(Ordering::Relaxed)
}

#[cfg(test)]
thread_local! {
    /// The Phone layout for one test alone: tests run side by side, each on a thread of its own.
    pub(crate) static PHONE_LAYOUT_IN_TEST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Opens the window and runs until it closes. With `connect`, streams that saved Host straight away.
pub fn run(connect: Option<String>) -> Result<(), String> {
    let store = ConfigStore::platform().map_err(|e| e.to_string())?;
    run_in(EventLoop::<UserEvent>::with_user_event(), store, connect)
}

/// The UI lab (`lumen --lab`): the app window against fake Hosts, with the Lab window beside it. The app runs with
/// the lab's own config dir, never the person's `lumen.toml` ([`crate::lab`]).
#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub fn run_lab() -> Result<(), String> {
    let store = crate::lab::LabStore::platform()?;
    run_with(EventLoop::<UserEvent>::with_user_event(), store.app_store(), None, Some(store))
}

/// [`run`] with an event loop builder a phone entry point has prepared (Android hands it the activity) and the
/// config store it chose (Android keeps it in the app's own data dir).
fn run_in(
    builder: EventLoopBuilder<UserEvent>,
    store: ConfigStore,
    connect: Option<String>,
) -> Result<(), String> {
    run_with(builder, store, connect, None)
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
type LabStore = crate::lab::LabStore;
#[cfg(any(target_os = "ios", target_os = "android"))]
type LabStore = ();

/// [`run_in`], in the UI lab when `lab` is given.
fn run_with(
    mut builder: EventLoopBuilder<UserEvent>,
    store: ConfigStore,
    connect: Option<String>,
    lab: Option<LabStore>,
) -> Result<(), String> {
    let runtime = net_runtime::NetRuntime::new().map_err(|e| format!("tokio runtime: {e}"))?;
    let config = store.load().map_err(|e| e.to_string())?;
    // Keep the client id from the first start.
    store.save(&config).map_err(|e| e.to_string())?;
    let input = store.input_config().map_err(|e| e.to_string())?;
    let event_loop = builder.build().map_err(|e| format!("event loop: {e}"))?;
    let proxy = event_loop.create_proxy();
    let resize = ResizeTracker::new(config.settings.resolution, Limits::default());
    // The UI lab sizes the window for its layout.
    let window_memory = match &lab {
        Some(_) => None,
        None => window_state::WindowMemory::open(store.root()),
    };
    let mut app = LumenApp {
        runtime,
        proxy,
        store,
        rows: hosts::merge_hosts(&config, &[]),
        config,
        input,
        discovered: Vec::new(),
        hosts_screen: HostsScreen::default(),
        screen: Screen::Hosts,
        connect: None,
        closing: None,
        win: None,
        window_memory,
        kept_gpu: None,
        egui_ctx: egui::Context::default(),
        slot: Arc::new(FrameSlot::default()),
        resize,
        orientation_watch: OrientationWatch::default(),
        generation: 0,
        modifiers: ModifiersState::empty(),
        grab_mouse: GrabMouse::default(),
        local_cursor: local_cursor::LocalCursor::default(),
        raw_motion: None,
        system_grab: None,
        keep_awake: keep_awake::KeepAwake::default(),
        connect_on_start: connect,
        field_keys: field_keys::FieldKeyboard::default(),
        redraw_later: redraw::RedrawLater::default(),
        look_again: look_again::LookAgain::new(cfg!(target_os = "ios")),
        background: Background::default(),
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        lab: None,
    };
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    if let Some(lab) = lab {
        app.lab = Some(Box::new(lab_window::LabShell::open(lab, app.proxy.clone())?));
    }
    #[cfg(any(target_os = "ios", target_os = "android"))]
    let _ = lab;
    app.refresh();
    event_loop
        .run_app(&mut app)
        .map_err(|e| format!("event loop: {e}"))
}

impl LumenApp {
    fn save_config(&mut self) {
        if let Err(e) = self.store.save(&self.config) {
            self.hosts_screen.message = Some(format!("Could not save settings: {e}"));
        }
        self.rows = hosts::merge_hosts(&self.config, &self.discovered);
    }

    fn redraw(&self) {
        if self.redraw_later.ask()
            && let Some(w) = &self.win
        {
            w.window.request_redraw();
        }
    }

    /// A frame or `about_to_wait` is over: a redraw asked for during it comes back as [`UserEvent::Redraw`].
    fn redraw_after_frame(&self) {
        if self.redraw_later.end() {
            let _ = self.proxy.send_event(UserEvent::Redraw);
        }
    }

    fn window_size(&self) -> (u32, u32) {
        self.win
            .as_ref()
            .map(|w| w.gpu.size())
            .unwrap_or((1280, 720))
    }

    fn send(&mut self, packets: impl IntoIterator<Item = proto_input::InputPacket>) {
        let packets: Vec<proto_input::InputPacket> = packets.into_iter().collect();
        self.keys_sent(&packets);
        if let Screen::Stream(s) = &self.screen
            && let Some(session) = &s.session
        {
            for p in packets {
                session.send_input(p);
            }
        }
    }
}
