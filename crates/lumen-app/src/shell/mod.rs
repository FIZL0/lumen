//! The app shell, one for every platform: winit for the window and input, wgpu for drawing, egui for the
//! screens and overlays. Screens: the Host list, pairing (the PIN shown big), connecting, and the Stream.
//!
//! The desktop `lumen` binary calls [`run`]; phones start in [`mobile`] (`android_main` on Android,
//! `lumen_main` on iOS), which build the same event loop with the platform's own pieces.
//!
//! The Stream follows option A of docs/ux.md (the pick is still open; F19 builds the chosen option): nothing is
//! drawn over the desktop except the stats overlay when turned on, the Key combo cheat sheet while the prefix is
//! held, and, at the first Stream only, a hint that names the prefix.

mod field_keys;
#[cfg(target_os = "android")]
mod game_activity;
mod gpu;
mod home_indicator;
mod keys;
mod look_again;
pub mod mobile;
pub(crate) mod safe_area;
pub mod touch;
mod overlay {
    pub mod combo_sheet;
    pub mod edge_menu;
    pub mod extra_keys;
    pub mod handle;
    pub mod hint;
    pub mod stats;
}
mod paired;
pub mod redraw;
mod soft_keys;
mod stream_focus;
mod x11_motion;
mod ui {
    pub mod hosts;
    pub mod look;
    pub mod pair;
    pub mod settings;
    // Also behind `phone_shots`, the phone layout check's way in; its other helpers serve the unit tests.
    #[cfg_attr(not(test), allow(dead_code))]
    pub mod shots;
}
#[doc(hidden)]
pub mod phone_shots;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use lumen_decode::CpuFrame;
use lumen_input::{Action, ComboEngine, InputConfig, Output};
use lumen_proto::discover::DiscoveredHost;
use lumen_proto::displays::HostDisplay;
use lumen_proto::http::App;
use lumen_proto::input::{self as proto_input, MouseButton as HostButton};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{
    DeviceEvent, DeviceId, ElementState, MouseButton, MouseScrollDelta, WindowEvent,
};
use winit::event_loop::{
    ActiveEventLoop, ControlFlow, EventLoop, EventLoopBuilder, EventLoopProxy,
};
use winit::keyboard::{ModifiersState, PhysicalKey};
use winit::window::{CursorGrabMode, Fullscreen, Window, WindowId};

use crate::clipboard::{self, ClipboardMode, ClipboardSync, HostRequest};
use crate::config::{AppConfig, ConfigStore, SavedHost};
use crate::grab::{self, GrabBackend, SystemKeyGrab};
use crate::hosts::{self, Connected, HostRow};
use crate::keymap::HostKeyboard;
use crate::more_settings;
use crate::portrait::{self, Orientation, OrientationWatch, PortraitChoice, Strategy};
use crate::resolution::{Limits, ResizeTracker, auto_bitrate_kbps, restart_needs_relaunch};
use crate::server_commands::{self, HostCommands};
use crate::session::{
    AfterStream, Session, SessionEvent, SessionSink, StreamRequest, StreamRestarts, next_display,
    no_display_list,
};
use crate::stats::{self, StatsLevel, StatusNotice, StreamStats};

use gpu::Gpu;
use keys::MappedKey;
use ui::hosts::{HostsAction, HostsScreen};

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
    /// Time to look for Hosts again ([`look_again`]: none was found on the LAN yet).
    LookAgain,
    Paired(Result<SavedHost, String>),
    Connected(Result<(Connected, App), String>),
    /// Wake was sent to the Host with this name: how many packets went out, or why none did.
    Woke(String, Result<usize, String>),
    /// The phone's soft keyboard typed something (`about_to_wait` takes it).
    SoftKeys,
    /// The system-key grab took keys outside winit (Windows hook, macOS tap): collect them.
    GrabKeys,
    /// The Host's display list, asked for by the next display Key combo during the Stream with this generation;
    /// `Ok(None)` when the Host has no display list.
    Displays(u64, Result<Option<Vec<HostDisplay>>, String>),
    /// The Host clipboard's reply to a clipboard sync request.
    Clipboard(ClipboardReply),
    /// A redraw asked for while a frame was drawn ([`redraw::RedrawLater`]).
    Redraw,
    /// X11, while grabbed: a relative mouse move read by [`x11_motion::RawMotion`].
    RawMotion(i32, i32),
}

/// What the Host said to a [`HostRequest`].
enum ClipboardReply {
    Fetched(Result<String, lumen_proto::http::HostError>),
    Sent(String, Result<(), lumen_proto::http::HostError>),
}

/// The newest decoded frame, waiting for the next redraw.
#[derive(Default)]
struct FrameSlot {
    frame: Mutex<Option<CpuFrame>>,
    /// A [`UserEvent::Frame`] is on its way; no need for another.
    signalled: AtomicBool,
}

struct Sink {
    generation: u64,
    proxy: EventLoopProxy<UserEvent>,
    slot: Arc<FrameSlot>,
}

impl SessionSink for Sink {
    fn event(&self, event: SessionEvent) {
        let _ = self
            .proxy
            .send_event(UserEvent::Session(self.generation, Box::new(event)));
    }

    fn frame(&self, frame: CpuFrame) {
        *self.slot.frame.lock().unwrap() = Some(frame);
        if !self.slot.signalled.swap(true, Ordering::AcqRel) {
            let _ = self.proxy.send_event(UserEvent::Frame);
        }
    }

    fn decoded_by(&self, decoder: &'static str) {
        let _ = self
            .proxy
            .send_event(UserEvent::DecodedBy(self.generation, decoder));
    }
}

struct Streaming {
    host_name: String,
    connected: Connected,
    app: App,
    session: Option<Session>,
    generation: u64,
    size: (u32, u32),
    started: bool,
    /// Set the Stream up again at this size once the running one has ended (after a window resize).
    restart_at: Option<(u32, u32)>,
    /// The times the Host dropped this Stream for a busy computer and lumen started it again.
    restarts: StreamRestarts,
    /// Portrait mode for this Stream (the setting at the start, then its Key combo).
    portrait: PortraitChoice,
    /// The Host display picked with the next display Key combo; `None` leaves it to the Host.
    display: Option<String>,
    stats: Option<StreamStats>,
    /// How much the stats overlay shows; its Key combo steps it.
    stats_level: StatsLevel,
    /// The bitrate asked of the Host for this Stream, for the full stats overlay.
    bitrate_kbps: u32,
    /// Size, codec and decoder of the started Stream, for the full stats overlay; empty until it starts.
    codec_text: String,
    engine: ComboEngine,
    keyboard: HostKeyboard,
    /// Since when the prefix (and nothing else) is held, for the cheat sheet.
    prefix_since: Option<Instant>,
    /// The cheat sheet was drawn in the last redraw.
    sheet_visible: bool,
    /// Until when the one-time hint naming the prefix shows (the first Stream only; `overlay::hint`).
    hint_until: Option<Instant>,
    /// Why the Stream started again (a busy-computer drop), kept on screen a while after the picture is back.
    notice: Option<StatusNotice>,
    /// Why Portrait mode has no tall desktop on this Host; shown when no `notice` is.
    portrait_notice: portrait::PortraitNotice,
    /// Phones: the soft keyboard toggle and the extra-keys row.
    soft_keys: soft_keys::SoftKeys,
    status: String,
    /// Phones: touch as trackpad, moving the Host's pointer.
    trackpad: touch::TouchTrackpad,
    /// Phones: the edge menu (a swipe in from the left edge) is open; touches are for it, not the Host.
    edge_menu: bool,
    /// Clipboard sync with an Apollo Host (none for Sunshine or with the setting off).
    clipboard: ClipboardSync,
    /// Its Host clipboard requests, made in order by [`LumenApp::clipboard_worker`].
    clipboard_queue: ClipboardQueue,
    /// Apollo's Host commands (none for Sunshine): the cheat sheet and the edge menu list them.
    host_commands: HostCommands,
}

type ClipboardQueue = tokio::sync::mpsc::UnboundedSender<HostRequest>;

/// Touch moves the Host's pointer like a trackpad only on phones; a desktop touchscreen is left alone.
const TOUCH_AS_TRACKPAD: bool = cfg!(any(target_os = "ios", target_os = "android"));

/// Tells the Stream's touch handling where the picture is fitted in the window (none before a frame), for
/// pinch to zoom, Direct touch and Touch passthrough.
fn set_picture(trackpad: &mut touch::TouchTrackpad, win: Option<&Window_>) {
    match win {
        Some(w) => trackpad.set_picture(w.gpu.presenter.fit_placement(w.gpu.size()), w.gpu.size()),
        None => trackpad.set_picture(None, (0, 0)),
    }
}

/// Says once a Stream why Portrait mode has no tall desktop on this Host, or takes that back when the Stream is
/// no longer wanted tall ([`portrait::PortraitNotice`]).
fn explain_portrait(s: &mut Streaming, virtual_display: bool, window: (u32, u32)) {
    let wanted = s.portrait.orientation(window);
    let reason = portrait::no_tall_desktop_reason(&s.connected.info, virtual_display, wanted);
    if s.portrait_notice.update(reason) {
        tracing::info!("{}", reason.unwrap_or_default());
    }
}

enum Screen {
    Hosts,
    Pairing {
        host: String,
        /// The address being paired with (a one-time PIN pairing starts again on it).
        address: String,
        /// The PIN lumen chose; `None` while pairing with Apollo's one-time PIN.
        pin: Option<String>,
        task: tokio::task::JoinHandle<()>,
    },
    Connecting {
        host: String,
    },
    Stream(Box<Streaming>),
}

struct Window_ {
    window: Arc<Window>,
    gpu: Gpu,
    egui: egui_winit::State,
    /// iPhone: the home indicator, hidden during a Stream.
    home_indicator: home_indicator::HomeIndicator,
}

struct LumenApp {
    runtime: tokio::runtime::Runtime,
    proxy: EventLoopProxy<UserEvent>,
    store: ConfigStore,
    config: AppConfig,
    input: InputConfig,
    discovered: Vec<DiscoveredHost>,
    rows: Vec<HostRow>,
    hosts_screen: HostsScreen,
    screen: Screen,
    win: Option<Window_>,
    egui_ctx: egui::Context,
    slot: Arc<FrameSlot>,
    resize: ResizeTracker,
    /// Phones: when a turn of the device needs a Stream of the other shape.
    orientation_watch: OrientationWatch,
    generation: u64,
    modifiers: ModifiersState,
    grabbed: bool,
    /// X11, while grabbed: relative mouse moves read on lumen's own X connection, which come once where
    /// winit's come twice ([`x11_motion`]). `None` elsewhere, and winit's `MouseMotion` is used.
    raw_motion: Option<x11_motion::RawMotion>,
    /// The system-key grab for the window, made at the first input grab; dropped before the window goes.
    system_grab: Option<SystemKeyGrab<Box<dyn GrabBackend>>>,
    /// A saved Host to connect to as soon as the window is open (`lumen connect <host>`).
    connect_on_start: Option<String>,
    /// iOS: the soft keyboard for lumen's own text fields (the Address field), outside a Stream.
    field_keys: field_keys::FieldKeyboard,
    /// Redraws asked for while a frame is drawn, asked for again after it (iOS drops them otherwise).
    redraw_later: redraw::RedrawLater,
    /// Looks for Hosts again when the app is in the front again (B31: after iOS's Local Network prompt).
    look_again: look_again::LookAgain,
}

/// The modifier a key sets, for keys the system-key grab took outside winit.
fn modifier_state(code: winit::keyboard::KeyCode) -> Option<ModifiersState> {
    use winit::keyboard::KeyCode as K;
    Some(match code {
        K::ControlLeft | K::ControlRight => ModifiersState::CONTROL,
        K::AltLeft | K::AltRight => ModifiersState::ALT,
        K::ShiftLeft | K::ShiftRight => ModifiersState::SHIFT,
        K::SuperLeft | K::SuperRight => ModifiersState::SUPER,
        _ => return None,
    })
}

/// The saved, paired Host that `target` names: its name, its `uniqueid` or one of its addresses.
fn find_saved(config: &AppConfig, target: &str) -> Option<String> {
    let joined = lumen_proto::discover::parse_address(target)
        .ok()
        .map(|(h, p)| hosts::join_address(&h, p));
    config
        .hosts
        .iter()
        .find(|h| {
            h.paired
                && (h.name.eq_ignore_ascii_case(target)
                    || h.unique_id == target
                    || joined.as_ref().is_some_and(|j| h.addresses.contains(j)))
        })
        .map(|h| h.unique_id.clone())
}

/// Opens the window and runs until it closes. With `connect`, streams that saved Host straight away.
pub fn run(connect: Option<String>) -> Result<(), String> {
    let store = ConfigStore::platform().map_err(|e| e.to_string())?;
    run_in(EventLoop::<UserEvent>::with_user_event(), store, connect)
}

/// [`run`] with an event loop builder a phone entry point has prepared (Android hands it the activity) and the
/// config store it chose (Android keeps it in the app's own data dir).
fn run_in(
    mut builder: EventLoopBuilder<UserEvent>,
    store: ConfigStore,
    connect: Option<String>,
) -> Result<(), String> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_name("lumen-net")
        .build()
        .map_err(|e| format!("tokio runtime: {e}"))?;
    let config = store.load().map_err(|e| e.to_string())?;
    // Keep the client id from the first start.
    store.save(&config).map_err(|e| e.to_string())?;
    let input = store.input_config().map_err(|e| e.to_string())?;
    let event_loop = builder.build().map_err(|e| format!("event loop: {e}"))?;
    let proxy = event_loop.create_proxy();
    let resize = ResizeTracker::new(config.settings.resolution, Limits::default());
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
        win: None,
        egui_ctx: egui::Context::default(),
        slot: Arc::new(FrameSlot::default()),
        resize,
        orientation_watch: OrientationWatch::default(),
        generation: 0,
        modifiers: ModifiersState::empty(),
        grabbed: false,
        raw_motion: None,
        system_grab: None,
        connect_on_start: connect,
        field_keys: field_keys::FieldKeyboard::default(),
        redraw_later: redraw::RedrawLater::default(),
        look_again: look_again::LookAgain::new(cfg!(target_os = "ios")),
    };
    app.refresh();
    event_loop
        .run_app(&mut app)
        .map_err(|e| format!("event loop: {e}"))
}

impl LumenApp {
    fn refresh(&mut self) {
        self.hosts_screen.searching = true;
        let config = self.config.clone();
        let proxy = self.proxy.clone();
        self.runtime.spawn(async move {
            let found = hosts::discover_hosts(&config).await;
            let _ = proxy.send_event(UserEvent::Discovered(found));
        });
    }

    /// A look for Hosts ended: look again now, a little later, or not ([`look_again`]).
    fn after_look(&mut self) {
        let on_host_list = matches!(self.screen, Screen::Hosts);
        let found_nearby = self.discovered.iter().any(|d| {
            d.addresses
                .iter()
                .any(|a| matches!(a.source, lumen_proto::discover::Source::Mdns))
        });
        match self.look_again.on_look_ended(on_host_list, found_nearby) {
            look_again::Next::Now => self.refresh(),
            look_again::Next::Later => {
                let proxy = self.proxy.clone();
                self.runtime.spawn(async move {
                    tokio::time::sleep(look_again::LOOK_AGAIN_AFTER).await;
                    let _ = proxy.send_event(UserEvent::LookAgain);
                });
            }
            look_again::Next::Stop => {}
        }
    }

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

    fn start_pairing(&mut self, address: String) {
        let pin = hosts::generate_pin();
        let (store, config, proxy, p) = (
            self.store.clone(),
            self.config.clone(),
            self.proxy.clone(),
            pin.clone(),
        );
        let addr = address.clone();
        let task = self.runtime.spawn(async move {
            let result = hosts::pair_host(&store, &config, &addr, &p).await;
            let _ = proxy.send_event(UserEvent::Paired(result));
        });
        let host = self
            .rows
            .iter()
            .find(|r| r.addresses.contains(&address))
            .map(|r| r.name.clone())
            .unwrap_or_else(|| address.clone());
        self.screen = Screen::Pairing {
            host,
            address,
            pin: Some(pin),
            task,
        };
    }

    /// Pairs with Apollo's one-time PIN instead of the PIN shown: the PIN pairing is given up (its cancel
    /// request goes to the Host) and a one-time PIN pairing starts on the same address.
    fn start_one_time_pin_pairing(&mut self, otp: String, passphrase: String) {
        let Screen::Pairing {
            host,
            address,
            task: pin_task,
            ..
        } = std::mem::replace(&mut self.screen, Screen::Hosts)
        else {
            return;
        };
        pin_task.abort();
        let (store, config, proxy, addr) = (
            self.store.clone(),
            self.config.clone(),
            self.proxy.clone(),
            address.clone(),
        );
        let task = self.runtime.spawn(async move {
            // Once the PIN pairing is dropped its cancel request is on its way; the one-time PIN pairing
            // waits for it (lumen_proto::pair), so it cannot end the new session on the Host.
            let _ = pin_task.await;
            let result = hosts::pair_host_otp(&store, &config, &addr, &otp, &passphrase).await;
            let _ = proxy.send_event(UserEvent::Paired(result));
        });
        self.screen = Screen::Pairing {
            host,
            address,
            pin: None,
            task,
        };
        self.redraw();
    }

    fn saved_host(&self, key: &str) -> Option<SavedHost> {
        self.config.host(key).cloned().or_else(|| {
            let row = self.rows.iter().find(|r| {
                r.unique_id == key || r.addresses.first().map(String::as_str) == Some(key)
            })?;
            Some(SavedHost {
                name: row.name.clone(),
                unique_id: row.unique_id.clone(),
                addresses: row.addresses.clone(),
                paired: row.paired,
                mac: row.mac.map(|m| m.to_string()),
            })
        })
    }

    fn start_connect(&mut self, key: String) {
        let Some(mut host) = self.saved_host(&key) else {
            return;
        };
        // Discovery may know more addresses (a LAN address and a Tailscale one): try them all.
        if let Some(row) = self.rows.iter().find(|r| r.unique_id == host.unique_id) {
            for a in &row.addresses {
                if !host.addresses.contains(a) {
                    host.addresses.push(a.clone());
                }
            }
        }
        let (store, config, proxy) = (self.store.clone(), self.config.clone(), self.proxy.clone());
        self.screen = Screen::Connecting {
            host: host.name.clone(),
        };
        self.runtime.spawn(async move {
            let result = async {
                let connected = hosts::connect(&store, &config, &host).await?;
                let app = hosts::desktop_app(&connected.client).await?;
                Ok((connected, app))
            }
            .await;
            let _ = proxy.send_event(UserEvent::Connected(result));
        });
    }

    /// Sends Wake to the offline Host of the row with this key; the Host list says how it went.
    fn start_wake(&mut self, key: String) {
        let Some(row) = self
            .rows
            .iter()
            .find(|r| r.unique_id == key || r.addresses.first().map(String::as_str) == Some(&key))
            .cloned()
        else {
            return;
        };
        let proxy = self.proxy.clone();
        self.runtime.spawn(async move {
            let result = hosts::wake_host(&row).await;
            let _ = proxy.send_event(UserEvent::Woke(row.name, result));
        });
    }

    fn window_size(&self) -> (u32, u32) {
        self.win
            .as_ref()
            .map(|w| w.gpu.size())
            .unwrap_or((1280, 720))
    }

    /// The refresh rate of the screen the window is on, in thousandths of a hertz, when the platform says it.
    fn screen_millihertz(&self) -> Option<u32> {
        self.win
            .as_ref()?
            .window
            .current_monitor()?
            .refresh_rate_millihertz()
    }

    /// Starts (or starts again) the Stream of `s` at `base` (the size from the resolution setting and the
    /// window), turned for Portrait mode or the device's rotation.
    fn launch_stream(&mut self, s: &mut Streaming, base: (u32, u32)) {
        self.generation += 1;
        let settings = &self.config.settings;
        let screen_millihertz = self.screen_millihertz();
        let fps = settings.fps.fps(screen_millihertz);
        let virtual_display = settings.virtual_display_for(&s.connected.info.unique_id);
        let strategy = Strategy::for_host(&s.connected.info, virtual_display);
        let plan = s.portrait.plan(
            base,
            self.window_size(),
            portrait::follows_device(),
            strategy,
        );
        let size = plan.size;
        if let Some(w) = &mut self.win {
            w.gpu.presenter.rotation = plan.rotation;
            w.gpu.presenter.scaling = settings.scaling.mode();
            // A new Stream starts fitted; the same Stream started again keeps its picture zoom.
            w.gpu.presenter.zoom = s.trackpad.zoom();
        }
        let request = StreamRequest {
            connected: s.connected.clone(),
            app: s.app.clone(),
            width: size.0,
            height: size.1,
            fps,
            bitrate_kbps: if settings.bitrate_kbps > 0 {
                settings.bitrate_kbps
            } else {
                auto_bitrate_kbps(size.0, size.1, fps)
            },
            codec: settings.codec,
            chroma: settings.chroma,
            virtual_display,
            audio: settings.audio,
            display: s.display.clone(),
        };
        s.bitrate_kbps = request.bitrate_kbps;
        let sink = Arc::new(Sink {
            generation: self.generation,
            proxy: self.proxy.clone(),
            slot: self.slot.clone(),
        });
        s.session = Some(Session::start(self.runtime.handle(), request, sink));
        s.generation = self.generation;
        s.size = size;
        s.started = false;
        s.status = format!("Setting up {}x{}…", size.0, size.1);
        tracing::info!(width = size.0, height = size.1, fps, screen_millihertz, rotation = ?plan.rotation, "setting up the Stream");
        explain_portrait(s, virtual_display, self.window_size());
        self.resize.stream_started(base);
    }

    /// Follows a new `base` size or orientation (a window resize, a turned phone, Portrait mode turned on or
    /// off): when the size to ask the Host for stays the same (a Host that cannot turn its display), only the
    /// picture turns; otherwise the Stream is set up again, with `status` shown meanwhile.
    fn follow_stream(&mut self, base: (u32, u32), status: String) {
        let window = self.window_size();
        let Screen::Stream(s) = &mut self.screen else {
            return;
        };
        let virtual_display = self
            .config
            .settings
            .virtual_display_for(&s.connected.info.unique_id);
        let plan = s.portrait.plan(
            base,
            window,
            portrait::follows_device(),
            Strategy::for_host(&s.connected.info, virtual_display),
        );
        if plan.size == s.size && s.session.is_some() && s.restart_at.is_none() {
            if let Some(w) = &mut self.win {
                w.gpu.presenter.rotation = plan.rotation;
            }
            // Turned with no new Stream to say it at.
            explain_portrait(s, virtual_display, window);
            self.resize.stream_started(base);
            self.redraw();
            return;
        }
        s.status = status;
        self.restart_stream(base);
    }

    /// Sets the running Stream up again at `base` (a new window size, or Portrait mode turned on or off).
    fn restart_stream(&mut self, base: (u32, u32)) {
        let Screen::Stream(s) = &mut self.screen else {
            return;
        };
        s.restart_at = Some(base);
        // Apollo makes its virtual display when the app starts and keeps its size on `/resume`: end the
        // app so the next `/launch` makes a display of the new size. Other Hosts take the new size on
        // `/resume` (Sunshine sets its display mode when no Stream is active).
        let relaunch = restart_needs_relaunch(
            s.connected.info.kind(),
            self.config
                .settings
                .virtual_display_for(&s.connected.info.unique_id),
        );
        match &s.session {
            Some(session) => session.stop(relaunch),
            None => {
                let Screen::Stream(mut s) = std::mem::replace(&mut self.screen, Screen::Hosts)
                else {
                    unreachable!()
                };
                s.restart_at = None;
                self.launch_stream(&mut s, base);
                self.screen = Screen::Stream(s);
            }
        }
    }

    fn begin_stream(&mut self, connected: Connected, app: App) {
        let host_name = connected.info.hostname.clone();
        let connected_kind = connected.info.kind();
        let host_commands = HostCommands::for_host(&connected.info);
        let clipboard_queue = self.clipboard_worker(connected.client.clone());
        let mut s = Box::new(Streaming {
            host_name,
            connected,
            app,
            session: None,
            generation: 0,
            size: (0, 0),
            started: false,
            restart_at: None,
            restarts: StreamRestarts::new(),
            portrait: self.config.settings.portrait,
            display: None,
            stats: None,
            stats_level: StatsLevel::Off,
            bitrate_kbps: 0,
            codec_text: String::new(),
            engine: ComboEngine::new(more_settings::with_prefix(
                &self.input.combos,
                self.config.settings.combo_prefix,
            )),
            keyboard: HostKeyboard::default(),
            prefix_since: None,
            sheet_visible: false,
            hint_until: None,
            notice: None,
            portrait_notice: portrait::PortraitNotice::default(),
            soft_keys: soft_keys::SoftKeys::default(),
            status: String::new(),
            trackpad: touch::TouchTrackpad::for_choice(
                self.config.settings.touch,
                self.input.gestures.clone(),
                self.win.as_ref().map_or(1.0, |w| w.window.scale_factor()),
            ),
            edge_menu: false,
            clipboard: ClipboardSync::new(ClipboardMode::for_host(
                connected_kind,
                self.config.settings.clipboard_sync,
            )),
            clipboard_queue,
            host_commands,
        });
        self.resize = ResizeTracker::new(self.config.settings.resolution, Limits::default());
        let size = self.resize.initial(self.window_size());
        self.launch_stream(&mut s, size);
        self.screen = Screen::Stream(s);
        let fullscreen = self
            .win
            .as_ref()
            .is_some_and(|w| w.window.fullscreen().is_some());
        self.apply_grab_choice(fullscreen);
    }

    fn end_stream(&mut self, message: Option<String>) {
        self.set_grab(false);
        if let Some(w) = &self.win {
            w.window.set_fullscreen(None);
            if let Screen::Stream(s) = &self.screen
                && s.soft_keys.keys.soft_keyboard_shown()
            {
                soft_keys::show(&w.window, false);
            }
        }
        self.screen = Screen::Hosts;
        self.hosts_screen.message = message;
        self.refresh();
    }

    fn set_grab(&mut self, on: bool) {
        self.grabbed = on;
        if !on {
            self.raw_motion = None;
        }
        if let Some(w) = &self.win {
            if on {
                // Before the grab, so the reader's selection is in place for the first move.
                if self.raw_motion.is_none() {
                    let proxy = self.proxy.clone();
                    self.raw_motion = x11_motion::RawMotion::start(
                        &w.window,
                        Box::new(move |dx, dy| {
                            let _ = proxy.send_event(UserEvent::RawMotion(dx, dy));
                        }),
                    );
                }
                let grabbed = w
                    .window
                    .set_cursor_grab(CursorGrabMode::Locked)
                    .or_else(|_| w.window.set_cursor_grab(CursorGrabMode::Confined));
                if let Err(e) = grabbed {
                    tracing::warn!("cursor grab: {e}");
                }
                w.window.set_cursor_visible(false);
            } else {
                let _ = w.window.set_cursor_grab(CursorGrabMode::None);
                w.window.set_cursor_visible(true);
            }
        }
        self.set_system_grab(on);
    }

    /// Turns Input grab on or off as the Input grab setting (Off, Fullscreen or Always) wants it for a window
    /// that is (or is about to be) `fullscreen`: at the start of a Stream and after the fullscreen Key combo.
    /// Off leaves it to the Key combo, which toggles it in between either way.
    fn apply_grab_choice(&mut self, fullscreen: bool) {
        if soft_keys::PHONE {
            return;
        }
        let Screen::Stream(s) = &mut self.screen else {
            return;
        };
        let (on, packets) = stream_focus::gained(
            &mut s.engine,
            &mut s.keyboard,
            self.config.settings.input_grab,
            fullscreen,
        );
        self.send(packets);
        let Some(on) = on else {
            return;
        };
        if self.grabbed != on {
            self.set_grab(on);
        }
    }

    /// Takes or gives back the system keys (Super, Alt+Tab, …); giving them back lifts every key still held.
    fn set_system_grab(&mut self, on: bool) {
        if self.system_grab.is_none() && on {
            let Some(w) = &self.win else {
                return;
            };
            let proxy = self.proxy.clone();
            let waker: grab::Waker = Arc::new(move || {
                let _ = proxy.send_event(UserEvent::GrabKeys);
            });
            self.system_grab = Some(SystemKeyGrab::new(grab::platform_backend(&w.window, waker)));
        }
        let Some(g) = &mut self.system_grab else {
            return;
        };
        let ups = g.set_wanted(on);
        if let grab::GrabStatus::Failed(e) = g.status()
            && let Screen::Stream(s) = &mut self.screen
        {
            s.status = format!("System keys stay local ({e})");
        }
        for code in ups {
            self.stream_key(code, false);
        }
    }

    /// Frames show which decoder decodes them: the overlay names that one, not the one opened at the start.
    fn on_decoded_by(&mut self, generation: u64, decoder: &str) {
        let Screen::Stream(s) = &mut self.screen else {
            return;
        };
        if generation != s.generation {
            return;
        }
        if stats::follow_decoder(&mut s.codec_text, &mut s.status, decoder) {
            tracing::info!("frames are decoded by {decoder}");
        }
    }

    fn on_session_event(&mut self, generation: u64, event: SessionEvent) {
        let Screen::Stream(s) = &mut self.screen else {
            return;
        };
        if generation != s.generation {
            return;
        }
        match event {
            SessionEvent::Started {
                width,
                height,
                codec,
                decoder,
                pen_touch,
            } => {
                s.started = true;
                // Touch passthrough on a Host without pen and touch support is Direct touch.
                let released = s.trackpad.host_takes_touch(pen_touch);
                if let Some(session) = &s.session {
                    for p in released {
                        session.send_input(p);
                    }
                }
                s.codec_text = stats::codec_text(width, height, codec, &decoder);
                s.status = s.codec_text.clone();
                tracing::info!("the Stream started");
                // A Stream started again after a busy drop: say why the picture froze for a while longer.
                if let Some(notice) = &mut s.notice {
                    notice.picture_back(Instant::now());
                }
                // The first Stream ever names the Key combo prefix once. Phones skip it: their Streams are
                // driven by touch, and the prefix needs a hardware keyboard.
                if !soft_keys::PHONE && self.config.take_prefix_hint() {
                    s.hint_until = Some(Instant::now() + overlay::hint::SHOW_FOR);
                    if let Err(e) = self.store.save(&self.config) {
                        tracing::warn!("could not remember the prefix hint: {e}");
                    }
                }
                // The Host clipboard is reachable once the Stream is up: send it the local text.
                self.send_local_clipboard();
            }
            SessionEvent::Stats(stats) => s.stats = Some(stats),
            ended @ (SessionEvent::Ended(_) | SessionEvent::Dropped { .. }) => {
                s.session = None;
                let after = s.restarts.after(&ended, Instant::now());
                let size = match (s.restart_at.take(), after) {
                    (Some(size), _) => Some(size),
                    // The Host dropped the Stream while this computer was too busy: start it again (the app
                    // still runs on the Host, so this is a `/resume`) at the size it had.
                    (None, Some(AfterStream::Restart)) => None,
                    (None, after) => {
                        let name = s.host_name.clone();
                        let why = match after {
                            Some(AfterStream::End(why)) => why,
                            _ => None,
                        };
                        self.end_stream(why.map(|e| format!("Stream with {name} ended: {e}")));
                        return;
                    }
                };
                let busy_drop = size.is_none();
                let window = self.window_size();
                let size = size.unwrap_or_else(|| {
                    self.resize
                        .current()
                        .unwrap_or_else(|| self.resize.initial(window))
                });
                let Screen::Stream(mut s) = std::mem::replace(&mut self.screen, Screen::Hosts)
                else {
                    unreachable!()
                };
                self.launch_stream(&mut s, size);
                if busy_drop {
                    let stalled = match ended {
                        SessionEvent::Dropped { stalled } => stalled,
                        _ => std::time::Duration::ZERO,
                    };
                    if crate::session::dropped_while_busy(stalled) {
                        tracing::info!(
                            "the Host dropped the Stream while this computer was busy; starting it again"
                        );
                    } else {
                        tracing::info!(
                            "the Host stopped answering (a restart or a network change); starting the Stream again"
                        );
                    }
                    let notice = StatusNotice::restart(stalled);
                    s.status = notice.text().to_string();
                    s.notice = Some(notice);
                }
                self.screen = Screen::Stream(s);
                self.redraw();
                return;
            }
        }
        self.redraw();
    }

    /// The Host's display list came for the next display Key combo: set the Stream up again on the display
    /// after the current one. Hosts without a display list (Apollo, Sunshine) answer with an error.
    fn switch_display(
        &mut self,
        generation: u64,
        result: Result<Option<Vec<HostDisplay>>, String>,
    ) {
        let window = self.window_size();
        let base = self
            .resize
            .current()
            .unwrap_or_else(|| self.resize.initial(window));
        let Screen::Stream(s) = &mut self.screen else {
            return;
        };
        if s.generation != generation || s.restart_at.is_some() {
            return;
        }
        let displays = match result {
            Ok(Some(d)) => d,
            Ok(None) => {
                s.status = "This Host cannot switch displays".into();
                self.redraw();
                return;
            }
            Err(e) => {
                s.status = format!("Could not get the Host's displays: {e}");
                self.redraw();
                return;
            }
        };
        let Some(next) = next_display(&displays, s.display.as_deref()) else {
            s.status = "The Host has only one display".into();
            self.redraw();
            return;
        };
        tracing::info!(display = %next.name, "switching the Host display");
        s.display = Some(next.id.clone());
        s.status = format!("Switching to {}…", next.name);
        // End the app too, so the Stream comes back with `/launch`: the Host picks its display when the app
        // starts, and `/resume` may keep the old one.
        match &s.session {
            Some(session) => {
                s.restart_at = Some(base);
                session.stop(true);
            }
            None => self.restart_stream(base),
        }
        self.redraw();
    }

    /// Runs a local action from a Key combo.
    fn run_action(&mut self, action: Action) {
        match action {
            Action::ToggleGrab => {
                let on = matches!(&self.screen, Screen::Stream(s) if s.engine.is_grabbed());
                self.set_grab(on);
            }
            Action::ToggleFullscreen => {
                if let Some(w) = &self.win {
                    let full = w.window.fullscreen().is_some();
                    w.window.set_fullscreen(if full {
                        None
                    } else {
                        Some(Fullscreen::Borderless(None))
                    });
                    // The window may report the new state only later (Wayland): use the one asked for.
                    self.apply_grab_choice(!full);
                }
            }
            Action::Quit => {
                if let Screen::Stream(s) = &mut self.screen
                    && let Some(session) = &s.session
                {
                    s.restart_at = None;
                    session.stop(true);
                    s.status = "Ending the Stream…".into();
                }
            }
            Action::ToggleStats => {
                if let Screen::Stream(s) = &mut self.screen {
                    s.stats_level = s.stats_level.next();
                }
            }
            Action::PasteAsTyping => {
                let typed = self.win.as_mut().map(|w| {
                    clipboard::paste_as_typing(&mut clipboard::system_clipboard(&mut w.egui))
                });
                match typed {
                    Some(Ok(packets)) => self.send(packets),
                    Some(Err(why)) => tracing::info!("Paste as typing: {why}"),
                    None => {}
                }
            }
            Action::TogglePortrait => {
                let window = self.window_size();
                let base = self
                    .resize
                    .current()
                    .unwrap_or_else(|| self.resize.initial(window));
                if let Screen::Stream(s) = &mut self.screen {
                    let strategy = Strategy::for_host(
                        &s.connected.info,
                        self.config
                            .settings
                            .virtual_display_for(&s.connected.info.unique_id),
                    );
                    let phone = portrait::follows_device();
                    s.portrait =
                        s.portrait
                            .toggled(self.config.settings.portrait, window, phone, strategy);
                    let shown = s.portrait.shown_orientation(window, phone, strategy);
                    let status = if shown == Some(Orientation::Portrait) {
                        "Turning to portrait…"
                    } else {
                        "Turning to landscape…"
                    };
                    self.follow_stream(base, status.into());
                }
            }
            Action::FitPicture => {
                if let Screen::Stream(s) = &mut self.screen {
                    s.trackpad.fit_picture();
                }
                if let Some(w) = &mut self.win {
                    w.gpu.presenter.zoom = lumen_render::Zoom::FIT;
                }
                self.redraw();
            }
            Action::NextDisplay => {
                if let Screen::Stream(s) = &mut self.screen {
                    // Ask the Host for its display list; `switch_display` picks the next one when it comes.
                    s.status = "Asking the Host for its displays…".into();
                    let (client, generation, proxy) =
                        (s.connected.client.clone(), s.generation, self.proxy.clone());
                    self.runtime.spawn(async move {
                        let result = match client.displays().await {
                            Ok(d) => Ok(Some(d)),
                            Err(e) if no_display_list(&e) => {
                                tracing::info!("the Host has no display list: {e}");
                                Ok(None)
                            }
                            Err(e) => Err(e.to_string()),
                        };
                        let _ = proxy.send_event(UserEvent::Displays(generation, result));
                    });
                }
            }
            // Not built yet.
            Action::SendCtrlAltDel => {
                tracing::info!("{action} is not available yet");
            }
        }
        self.redraw();
    }

    fn engine_outputs(&mut self, outputs: Vec<Output>) {
        for output in outputs {
            match output {
                Output::Host(event) => {
                    if let Screen::Stream(s) = &mut self.screen
                        && let Some(packet) = s.keyboard.engine_event(event)
                        && let Some(session) = &s.session
                    {
                        session.send_input(packet);
                    }
                }
                Output::Action(action) => self.run_action(action),
            }
        }
    }

    fn stream_key(&mut self, code: winit::keyboard::KeyCode, pressed: bool) {
        if let Some(g) = &mut self.system_grab {
            g.key(code, pressed);
        }
        let Screen::Stream(s) = &mut self.screen else {
            return;
        };
        // A modifier latched in the phone's extra-keys row: the key goes with it as one chord.
        let engine_key = match keys::map(code) {
            Some(MappedKey::Engine(key)) => Some(key),
            _ => None,
        };
        if let Some(packets) = s
            .soft_keys
            .latched_key(code, engine_key, pressed, &mut s.keyboard)
        {
            self.send(packets);
            return;
        }
        let Screen::Stream(s) = &mut self.screen else {
            return;
        };
        match keys::map(code) {
            Some(MappedKey::Engine(key)) => {
                let prefix_held = s.prefix_since.is_some();
                match s
                    .host_commands
                    .key(key, pressed, prefix_held, s.engine.bindings())
                {
                    server_commands::KeyUse::Run(index) => {
                        // As for a Key combo: the Host must not keep the prefix modifiers held.
                        let outputs = s.engine.release_host_keys();
                        self.engine_outputs(outputs);
                        self.run_host_command(index);
                        return;
                    }
                    server_commands::KeyUse::Swallow => return,
                    server_commands::KeyUse::Pass => {}
                }
                let Screen::Stream(s) = &mut self.screen else {
                    return;
                };
                let event = if pressed {
                    lumen_input::KeyEvent::down(key)
                } else {
                    lumen_input::KeyEvent::up(key)
                };
                let outputs = s.engine.key(event);
                self.engine_outputs(outputs);
            }
            // A release is only sent for a key the Host holds (focus loss may have released it already).
            Some(MappedKey::Direct(key)) if pressed || s.keyboard.is_down(key) => {
                let packet = s.keyboard.packet(key, pressed);
                if let Some(session) = &s.session {
                    session.send_input(packet);
                }
            }
            Some(MappedKey::Direct(_)) => {}
            None => {}
        }
    }

    fn update_prefix(&mut self) {
        let Screen::Stream(s) = &mut self.screen else {
            return;
        };
        let held: Vec<lumen_input::Modifier> = [
            (ModifiersState::CONTROL, lumen_input::Modifier::Ctrl),
            (ModifiersState::ALT, lumen_input::Modifier::Alt),
            (ModifiersState::SHIFT, lumen_input::Modifier::Shift),
            (ModifiersState::SUPER, lumen_input::Modifier::Super),
        ]
        .into_iter()
        .filter(|(state, _)| self.modifiers.contains(*state))
        .map(|(_, m)| m)
        .collect();
        let prefix: Vec<lumen_input::Modifier> =
            s.engine.bindings().prefix().iter().copied().collect();
        let exact = held.len() == prefix.len() && prefix.iter().all(|m| held.contains(m));
        s.prefix_since = match (exact, s.prefix_since) {
            (true, Some(t)) => Some(t),
            (true, None) => Some(Instant::now()),
            (false, _) => None,
        };
    }

    /// Clipboard sync: send the local clipboard's text to the Host when it has something new.
    fn send_local_clipboard(&mut self) {
        let (Screen::Stream(s), Some(w)) = (&mut self.screen, &mut self.win) else {
            return;
        };
        let request = s
            .clipboard
            .focus_gained(&mut clipboard::system_clipboard(&mut w.egui));
        if let Some(request) = request {
            self.host_clipboard(request);
        }
    }

    /// Clipboard sync: makes `request` of the Host clipboard; the reply comes back as a
    /// [`UserEvent::Clipboard`].
    fn host_clipboard(&self, request: HostRequest) {
        if let Screen::Stream(s) = &self.screen {
            let _ = s.clipboard_queue.send(request);
        }
    }

    /// Clipboard sync: the task that makes a Stream's Host clipboard requests one at a time, in order, so a
    /// fetch never returns the Host's old text after a send that was asked for first. It ends with the Stream
    /// (when the sender is dropped).
    fn clipboard_worker(&self, client: lumen_proto::HostClient) -> ClipboardQueue {
        let (queue, mut requests) = tokio::sync::mpsc::unbounded_channel::<HostRequest>();
        let proxy = self.proxy.clone();
        self.runtime.spawn(async move {
            while let Some(request) = requests.recv().await {
                let reply = match request {
                    HostRequest::Fetch => ClipboardReply::Fetched(client.clipboard_text().await),
                    HostRequest::Send(text) => {
                        let result = client.set_clipboard_text(&text).await;
                        ClipboardReply::Sent(text, result)
                    }
                };
                let _ = proxy.send_event(UserEvent::Clipboard(reply));
            }
        });
        queue
    }

    fn on_clipboard_reply(&mut self, reply: ClipboardReply) {
        let (Screen::Stream(s), Some(w)) = (&mut self.screen, &mut self.win) else {
            return;
        };
        match reply {
            ClipboardReply::Sent(text, result) => s.clipboard.sent(text, result),
            ClipboardReply::Fetched(result) => s
                .clipboard
                .fetched(result, &mut clipboard::system_clipboard(&mut w.egui)),
        }
    }

    fn send(&self, packets: impl IntoIterator<Item = proto_input::InputPacket>) {
        if let Screen::Stream(s) = &self.screen
            && let Some(session) = &s.session
        {
            for p in packets {
                session.send_input(p);
            }
        }
    }

    /// What the phone's soft keyboard typed, to the Host through the extra-keys row's latches.
    fn soft_key_typed(&mut self, typed: Vec<crate::soft_keyboard::SoftKey>) {
        if typed.is_empty() {
            return;
        }
        let Screen::Stream(s) = &mut self.screen else {
            return;
        };
        let mut packets = Vec::new();
        for t in typed {
            packets.extend(s.soft_keys.typed(t, &mut s.keyboard));
        }
        self.send(packets);
        // A latch the text used up: draw the row without it.
        self.redraw();
    }

    /// A tap on the phone's keyboard toolbar.
    fn extra_keys_tap(&mut self, tap: overlay::extra_keys::Tap) {
        let Screen::Stream(s) = &mut self.screen else {
            return;
        };
        let mut action = None;
        let packets = match tap {
            overlay::extra_keys::Tap::Toggle => {
                self.toggle_soft_keyboard();
                Vec::new()
            }
            overlay::extra_keys::Tap::Key(key) => s.soft_keys.keys.press(key, &mut s.keyboard),
            overlay::extra_keys::Tap::More => {
                s.soft_keys.keys.toggle_more();
                Vec::new()
            }
            overlay::extra_keys::Tap::MoreKey(key) => {
                let press = s.soft_keys.keys.press_more(key, &mut s.keyboard);
                action = press.action;
                press.packets
            }
            overlay::extra_keys::Tap::Handle(handle) => {
                s.soft_keys.keys.set_handle(handle);
                Vec::new()
            }
        };
        self.send(packets);
        if let Some(action) = action {
            self.run_action(action);
        }
        self.redraw();
    }

    /// A tap in the open edge menu: close it, and run the action picked, if any.
    fn edge_menu_tap(&mut self, tap: overlay::edge_menu::EdgeMenuTap) {
        let Screen::Stream(s) = &mut self.screen else {
            return;
        };
        // A Host command's row and the question's Cancel keep the menu open; Run closes it.
        let host_tap = match tap {
            overlay::edge_menu::EdgeMenuTap::HostCommand(t) => Some(t),
            _ => None,
        };
        match host_tap {
            Some(server_commands::Tap::Ask(index)) => {
                s.host_commands.asking = Some(index);
                self.redraw();
                return;
            }
            Some(server_commands::Tap::Back) => {
                s.host_commands.asking = None;
                self.redraw();
                return;
            }
            Some(server_commands::Tap::Run(_)) | None => {}
        }
        s.host_commands.asking = None;
        s.edge_menu = false;
        // Forget the finger that swiped the menu open; its updates never reached the trackpad after.
        let packets = s.trackpad.release();
        self.send(packets);
        match tap {
            overlay::edge_menu::EdgeMenuTap::Run(action) => self.run_action(action),
            overlay::edge_menu::EdgeMenuTap::HostCommand(server_commands::Tap::Run(index)) => {
                self.run_host_command(index)
            }
            _ => {}
        }
        self.redraw();
    }

    /// Asks the Host to run its command `index` (Apollo's Host commands).
    fn run_host_command(&mut self, index: u8) {
        if let Screen::Stream(s) = &self.screen
            && let Some(session) = &s.session
        {
            session.run_host_command(index);
        }
    }

    /// Shows the phone's soft keyboard, or hides it when it is up (the toolbar's keyboard button, the
    /// keyboard handle, or a Touch gesture).
    fn toggle_soft_keyboard(&mut self) {
        let Screen::Stream(s) = &mut self.screen else {
            return;
        };
        let shown = s.soft_keys.toggle();
        if let Some(w) = &self.win {
            soft_keys::show(&w.window, shown);
        }
    }

    /// Handles a window event while streaming; true when it was input for the Host.
    fn stream_input(&mut self, event: &WindowEvent) -> bool {
        match event {
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    self.stream_key(code, event.state == ElementState::Pressed);
                }
                true
            }
            WindowEvent::Ime(winit::event::Ime::Commit(text)) => {
                self.soft_key_typed(vec![crate::soft_keyboard::SoftKey::Text(text.clone())]);
                true
            }
            WindowEvent::ModifiersChanged(m) => {
                self.modifiers = m.state();
                self.update_prefix();
                self.redraw();
                true
            }
            WindowEvent::Focused(false) => {
                if let Screen::Stream(s) = &mut self.screen {
                    // The input grab ends with focus (below): the engine stops sending Super too.
                    let mut packets = stream_focus::lost(&mut s.engine, &mut s.keyboard);
                    packets.extend(s.trackpad.release());
                    s.prefix_since = None;
                    s.sheet_visible = false;
                    s.soft_keys.focus_lost();
                    self.send(packets);
                }
                self.set_grab(false);
                // The person may have copied something on the Host to paste elsewhere: fetch it.
                if let Screen::Stream(s) = &mut self.screen
                    && let Some(request) = s.clipboard.focus_lost()
                {
                    self.host_clipboard(request);
                }
                true
            }
            WindowEvent::Focused(true) => {
                // Input grab ended with focus: put it back as the setting wants (Always, or Fullscreen in a
                // fullscreen window), or Super stays local for the rest of the Stream.
                let fullscreen = self
                    .win
                    .as_ref()
                    .is_some_and(|w| w.window.fullscreen().is_some());
                self.apply_grab_choice(fullscreen);
                self.send_local_clipboard();
                false
            }
            WindowEvent::CursorMoved { position, .. } => {
                if self.grabbed {
                    return true;
                }
                let Screen::Stream(s) = &self.screen else {
                    return false;
                };
                if !s.started {
                    return true;
                }
                let Some(gpu) = self.win.as_ref().map(|w| &w.gpu) else {
                    return true;
                };
                if let Some(p) = gpu.presenter.placement(gpu.size()) {
                    let x = (position.x - f64::from(p.x)).clamp(0.0, f64::from(p.width.max(1) - 1));
                    let y =
                        (position.y - f64::from(p.y)).clamp(0.0, f64::from(p.height.max(1) - 1));
                    // A turned picture (Portrait mode on a Host that cannot turn its display): the point
                    // in the Stream's own axes.
                    let ((x, y), (w, h)) = portrait::unrotate(
                        (x, y),
                        (f64::from(p.width), f64::from(p.height)),
                        p.rotation,
                    );
                    let clamp16 = |v: f64| v.clamp(0.0, f64::from(i16::MAX)) as i16;
                    self.send([proto_input::mouse_position_packet(
                        clamp16(x),
                        clamp16(y),
                        clamp16(w),
                        clamp16(h),
                    )]);
                }
                true
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let button = match button {
                    MouseButton::Left => HostButton::Left,
                    MouseButton::Right => HostButton::Right,
                    MouseButton::Middle => HostButton::Middle,
                    MouseButton::Back => HostButton::X1,
                    MouseButton::Forward => HostButton::X2,
                    MouseButton::Other(_) => return true,
                };
                self.send([proto_input::mouse_button_packet(
                    button,
                    *state == ElementState::Pressed,
                )]);
                true
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let (dx, dy) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => (
                        x * f32::from(proto_input::WHEEL_DELTA),
                        y * f32::from(proto_input::WHEEL_DELTA),
                    ),
                    // About 40 pixels per notch, as browsers scroll.
                    MouseScrollDelta::PixelDelta(p) => (p.x as f32 * 3.0, p.y as f32 * 3.0),
                };
                let to16 =
                    |v: f32| v.round().clamp(f32::from(i16::MIN), f32::from(i16::MAX)) as i16;
                let mut packets = Vec::new();
                if to16(dy) != 0 {
                    packets.push(proto_input::scroll_packet(to16(dy)));
                }
                if to16(dx) != 0 {
                    packets.push(proto_input::horizontal_scroll_packet(to16(dx)));
                }
                self.send(packets);
                true
            }
            WindowEvent::Touch(t) if TOUCH_AS_TRACKPAD => {
                if let Screen::Stream(s) = &mut self.screen {
                    if s.edge_menu {
                        // The open edge menu has the touches (egui saw them before this).
                        return true;
                    }
                    set_picture(&mut s.trackpad, self.win.as_ref());
                    let result = s.trackpad.touch(t, Instant::now());
                    let zoom = s.trackpad.zoom();
                    if result.open_edge_menu {
                        // Only a lone finger opens it, so the Host has no button held down.
                        s.edge_menu = true;
                        self.redraw();
                        return true;
                    }
                    if result.zoomed {
                        // A pinch zoomed or panned the picture.
                        if let Some(w) = &mut self.win {
                            w.gpu.presenter.zoom = zoom;
                        }
                        self.redraw();
                    }
                    self.send(result.packets);
                    for action in result.actions {
                        self.run_action(action);
                    }
                    if result.toggle_keyboard && soft_keys::PHONE {
                        self.toggle_soft_keyboard();
                        self.redraw();
                    }
                }
                true
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                if let Screen::Stream(s) = &mut self.screen {
                    s.trackpad.set_scale(*scale_factor);
                }
                false
            }
            _ => false,
        }
    }

    fn draw(&mut self) {
        // The newest decoded frame, if one came since the last redraw.
        self.slot.signalled.store(false, Ordering::Release);
        let frame = self.slot.frame.lock().unwrap().take();
        let Some(win) = self.win.as_mut() else { return };
        // Every screen change asks for a redraw, so the home indicator follows the screen from here.
        win.home_indicator.follow(&win.window, &self.screen);
        if let Some(frame) = frame
            && let Err(e) = win.gpu.upload(&frame)
        {
            tracing::warn!("present frame: {e}");
        }

        let mut raw = win.egui.take_egui_input(&win.window);
        raw.events.extend(self.field_keys.take_events());
        if let Some(insets) = safe_area::platform_insets(&win.window) {
            raw.safe_area_insets = Some(insets);
        }
        let mut action = None;
        let mut pair_action = ui::pair::Action::None;
        let mut extra_keys_tap = None;
        let mut edge_menu_tap = None;
        let mut toolbar = None;
        let streaming = matches!(self.screen, Screen::Stream(_));
        if let Screen::Stream(s) = &mut self.screen {
            s.sheet_visible = s
                .prefix_since
                .is_some_and(|t| t.elapsed() >= overlay::combo_sheet::HOLD);
            // The hint goes after its time, or once the prefix is held (the cheat sheet takes over).
            if s.prefix_since.is_some() || s.hint_until.is_some_and(|t| Instant::now() >= t) {
                s.hint_until = None;
            }
            if s.notice
                .as_ref()
                .is_some_and(|n| !n.showing(Instant::now()))
            {
                s.notice = None;
            }
            s.portrait_notice
                .tick(s.started && s.notice.is_none(), Instant::now());
        }
        let ctx = self.egui_ctx.clone();
        // Screens stay clear of the status bar, the Dynamic Island, cutouts and system bars.
        let output = ctx.run_ui(raw, |ui| {
            safe_area::inside(ui, |ui| match &self.screen {
                Screen::Hosts => {
                    action = self
                        .hosts_screen
                        .show(ui, &self.rows, &mut self.config.settings);
                }
                Screen::Pairing {
                    host, address, pin, ..
                } => {
                    // The pairing sheet slides over the Host list.
                    self.hosts_screen.show_behind(ui, &self.rows);
                    pair_action = ui::pair::show(ui, host, address, pin.as_deref());
                }
                Screen::Connecting { host } => {
                    ui.vertical_centered(|ui| {
                        ui.add_space(ui.available_height() * 0.4);
                        ui.spinner();
                        ui.label(format!("Connecting to {host}…"));
                    });
                }
                Screen::Stream(s) => {
                    let ctx = ui.ctx().clone();
                    overlay::stats::show(
                        &ctx,
                        s.stats_level,
                        s.stats.as_ref(),
                        &s.status,
                        &s.codec_text,
                        s.bitrate_kbps,
                        s.started,
                        s.notice
                            .as_ref()
                            .map(StatusNotice::text)
                            .or(s.portrait_notice.text()),
                    );
                    if s.sheet_visible {
                        overlay::combo_sheet::show(&ctx, s.engine.bindings(), &s.host_commands);
                    }
                    if s.hint_until.is_some() {
                        let prefix = overlay::combo_sheet::prefix_text(s.engine.bindings());
                        overlay::hint::show(&ctx, &prefix);
                    }
                    if soft_keys::PHONE {
                        let (tap, rect) =
                            overlay::extra_keys::show(&ctx, &s.soft_keys.keys, s.engine.bindings());
                        extra_keys_tap = tap;
                        toolbar = Some(rect);
                        if s.edge_menu {
                            edge_menu_tap = overlay::edge_menu::show(&ctx, &s.host_commands);
                        }
                    }
                }
            })
        });
        if let Screen::Stream(s) = &mut self.screen {
            s.soft_keys.toolbar = toolbar;
        }
        win.egui
            .handle_platform_output(&win.window, output.platform_output.clone());
        if field_keys::NEEDED {
            self.field_keys
                .update(!streaming && output.platform_output.ime.is_some());
        }
        self.field_keys.note_focus(ctx.memory(|m| m.focused()));
        let ppp = output.pixels_per_point;
        let repaint = output
            .viewport_output
            .values()
            .any(|v| v.repaint_delay.is_zero());
        win.gpu.render(streaming, &ctx, output, ppp);
        if repaint && self.redraw_later.ask() {
            win.window.request_redraw();
        }

        match pair_action {
            ui::pair::Action::None => {}
            ui::pair::Action::Cancel => {
                if let Screen::Pairing { task, .. } = &self.screen {
                    // Dropping the pairing future sends the pairing cancel request to the Host.
                    task.abort();
                    self.screen = Screen::Hosts;
                    self.redraw();
                }
            }
            ui::pair::Action::UseOneTimePin { pin, passphrase } => {
                self.start_one_time_pin_pairing(pin, passphrase)
            }
        }
        if let Some(action) = action {
            self.hosts_action(action);
        }
        if let Some(tap) = extra_keys_tap {
            self.extra_keys_tap(tap);
        }
        if let Some(tap) = edge_menu_tap {
            self.edge_menu_tap(tap);
        }
    }

    fn hosts_action(&mut self, action: HostsAction) {
        self.hosts_screen.message = None;
        match action {
            HostsAction::Refresh => self.refresh(),
            HostsAction::Pair(address) => self.start_pairing(address),
            HostsAction::PairOneTimePin(address) => {
                self.start_pairing(address);
                // The pairing sheet opens on Apollo's one-time PIN form instead of the PIN.
                if let Screen::Pairing { pin: Some(pin), .. } = &self.screen {
                    ui::pair::open_one_time_pin_form(&self.egui_ctx, pin);
                }
            }
            HostsAction::Add(address) => match lumen_proto::discover::parse_address(&address) {
                Ok((host, port)) => {
                    let joined = hosts::join_address(&host, port);
                    self.config.upsert_host(SavedHost {
                        name: String::new(),
                        unique_id: String::new(),
                        addresses: vec![joined],
                        paired: false,
                        mac: None,
                    });
                    self.hosts_screen.address.clear();
                    self.save_config();
                    self.refresh();
                }
                Err(e) => self.hosts_screen.message = Some(e.to_string()),
            },
            HostsAction::Connect(key) => self.start_connect(key),
            HostsAction::Forget(key) => {
                if self.config.remove_host(&key) {
                    let _ = self.store.remove_host_cert(&key);
                } else {
                    self.config
                        .hosts
                        .retain(|h| h.addresses.first() != Some(&key));
                }
                self.save_config();
            }
            HostsAction::Wake(key) => self.start_wake(key),
            HostsAction::SettingsChanged => self.save_config(),
        }
        self.redraw();
    }
}

impl ApplicationHandler<UserEvent> for LumenApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.win.is_some() {
            // In the front again (iOS): after the Local Network prompt, or back from another app.
            let on_host_list = matches!(self.screen, Screen::Hosts);
            let searching = self.hosts_screen.searching;
            if self.look_again.on_return(on_host_list, searching) {
                self.refresh();
                self.redraw();
            }
            return;
        }
        let attrs = Window::default_attributes().with_title("lumen");
        // A phone's window is the whole screen; only a desktop window gets a starting size.
        let attrs = if cfg!(any(target_os = "ios", target_os = "android")) {
            attrs
        } else {
            attrs.with_inner_size(PhysicalSize::new(1280, 800))
        };
        let window = match event_loop.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                eprintln!("lumen: could not open a window: {e}");
                event_loop.exit();
                return;
            }
        };
        let gpu = match Gpu::new(window.clone()) {
            Ok(g) => g,
            Err(e) => {
                eprintln!("lumen: {e}");
                event_loop.exit();
                return;
            }
        };
        let egui = egui_winit::State::new(
            self.egui_ctx.clone(),
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            window.theme(),
            None,
        );
        self.win = Some(Window_ {
            window,
            gpu,
            egui,
            home_indicator: home_indicator::HomeIndicator::default(),
        });
        if soft_keys::PHONE {
            soft_keys::setup(event_loop);
            let proxy = self.proxy.clone();
            crate::soft_keyboard::set_waker(move || {
                let _ = proxy.send_event(UserEvent::SoftKeys);
            });
        }
        if let Some(target) = self.connect_on_start.take() {
            match find_saved(&self.config, &target) {
                Some(key) => self.start_connect(key),
                None => {
                    self.hosts_screen.message =
                        Some(format!("No paired Host called {target}: pair it first"))
                }
            }
        }
        self.redraw();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match &event {
            WindowEvent::CloseRequested => {
                if let Screen::Stream(s) = &self.screen
                    && let Some(session) = &s.session
                {
                    // Leave the Host's app running, as closing a window should; the session's Drop also
                    // stops it, but the runtime must get the chance to tear down before the process exits.
                    session.stop(false);
                    std::thread::sleep(std::time::Duration::from_millis(300));
                }
                event_loop.exit();
                return;
            }
            WindowEvent::Resized(size) => {
                if let Some(w) = &mut self.win {
                    w.gpu.resize(size.width, size.height);
                }
                let turned = self
                    .orientation_watch
                    .window_resized((size.width, size.height));
                if matches!(self.screen, Screen::Stream(_)) {
                    self.resize
                        .window_resized((size.width, size.height), Instant::now());
                    // A phone turned with a fixed resolution: the window-size tracker ignores it, so the
                    // Stream follows the device here (a following resolution restarts through the tracker).
                    if turned.is_some()
                        && matches!(&self.screen, Screen::Stream(s) if s.portrait == PortraitChoice::FollowDevice)
                        && matches!(
                            self.config.settings.resolution,
                            crate::resolution::ResolutionChoice::Fixed { .. }
                        )
                        && let Some(base) = self.resize.current()
                    {
                        self.follow_stream(base, "Following the device's turn…".into());
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                self.redraw_later.begin();
                self.draw();
                self.redraw_after_frame();
                return;
            }
            _ => {}
        }
        if matches!(self.screen, Screen::Stream(_)) {
            // Phones: taps and touches reach the keyboard toolbar first; one on it is not for the Host.
            let pointer = matches!(
                event,
                WindowEvent::Touch(_)
                    | WindowEvent::MouseInput { .. }
                    | WindowEvent::CursorMoved { .. }
                    | WindowEvent::CursorLeft { .. }
                    | WindowEvent::MouseWheel { .. }
            );
            if soft_keys::PHONE
                && pointer
                && let Some(w) = &mut self.win
            {
                let response = w.egui.on_window_event(&w.window, &event);
                if response.repaint {
                    w.window.request_redraw();
                }
                let on_toolbar = match (&event, &mut self.screen) {
                    (WindowEvent::Touch(t), Screen::Stream(s)) => {
                        let ppp = egui_winit::pixels_per_point(&self.egui_ctx, &w.window);
                        let at = egui::pos2(
                            (t.location.x / f64::from(ppp)) as f32,
                            (t.location.y / f64::from(ppp)) as f32,
                        );
                        s.soft_keys.touch_on_toolbar(t.id, t.phase, at)
                    }
                    _ => false,
                };
                if response.consumed || on_toolbar {
                    return;
                }
            }
            self.stream_input(&event);
        } else if let Some(w) = &mut self.win {
            let response = w.egui.on_window_event(&w.window, &event);
            if response.repaint {
                w.window.request_redraw();
            }
        }
    }

    /// The system-key grab holds raw handles into the window and the event loop's display: let it go first.
    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        self.system_grab = None;
    }

    /// Android takes the native window away when the app goes to the background; drop the surface with it, and
    /// `resumed` opens a new one when the app comes back. Other platforms keep their window.
    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        if cfg!(target_os = "android") {
            self.system_grab = None;
            self.win = None;
            // The soft keyboard goes with the window.
            if let Screen::Stream(s) = &mut self.screen {
                s.soft_keys.keys.set_soft_keyboard(false);
                s.soft_keys.focus_lost();
            }
        }
    }

    fn device_event(&mut self, _event_loop: &ActiveEventLoop, _id: DeviceId, event: DeviceEvent) {
        // On X11 the moves come from `raw_motion` instead: winit gets each one twice while it grabs the pointer.
        if let DeviceEvent::MouseMotion { delta } = event
            && self.grabbed
            && self.raw_motion.is_none()
        {
            self.send(proto_input::mouse_motion_packets(
                delta.0.round() as i32,
                delta.1.round() as i32,
            ));
        }
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Frame | UserEvent::Redraw => self.redraw(),
            UserEvent::SoftKeys => {}
            UserEvent::RawMotion(dx, dy) => {
                if self.grabbed {
                    self.send(proto_input::mouse_motion_packets(dx, dy));
                }
            }
            UserEvent::GrabKeys => {
                let keys = self
                    .system_grab
                    .as_mut()
                    .map(|g| g.take_captured())
                    .unwrap_or_default();
                for k in keys {
                    // The hook or tap swallowed the key, so winit sends no ModifiersChanged for it: keep
                    // the modifier state (the Key combo cheat sheet's prefix hold) here instead.
                    if let Some(m) = modifier_state(k.code) {
                        self.modifiers.set(m, k.pressed);
                        self.update_prefix();
                        self.redraw();
                    }
                    self.stream_key(k.code, k.pressed);
                }
            }
            UserEvent::Clipboard(reply) => self.on_clipboard_reply(reply),
            UserEvent::Session(generation, e) => self.on_session_event(generation, *e),
            UserEvent::DecodedBy(generation, decoder) => self.on_decoded_by(generation, decoder),
            UserEvent::Displays(generation, result) => self.switch_display(generation, result),
            UserEvent::Discovered(found) => {
                self.hosts_screen.searching = false;
                // Saved Hosts learn their uniqueid and name when they answer.
                for d in &found {
                    let addresses: Vec<String> = d
                        .addresses
                        .iter()
                        .map(|a| hosts::join_address(&a.address, a.port))
                        .collect();
                    self.config
                        .learn_host(&d.unique_id, &d.info.hostname, &addresses);
                }
                self.discovered = found;
                self.save_config();
                self.redraw();
                self.after_look();
            }
            UserEvent::LookAgain => {
                if matches!(self.screen, Screen::Hosts) && !self.hosts_screen.searching {
                    self.refresh();
                    self.redraw();
                }
            }
            UserEvent::Paired(result) => {
                if !matches!(self.screen, Screen::Pairing { .. }) {
                    return;
                }
                self.screen = Screen::Hosts;
                match result {
                    Ok(host) => {
                        self.hosts_screen.message = Some(format!("Paired with {}", host.name));
                        // Not save_config: it would rebuild the rows from discovery alone.
                        self.rows =
                            paired::rows_after_pairing(&mut self.config, &self.discovered, host);
                        if let Err(e) = self.store.save(&self.config) {
                            self.hosts_screen.message =
                                Some(format!("Could not save settings: {e}"));
                        }
                        // Discovery now looks at the saved address too, so the row stays online.
                        self.refresh();
                    }
                    Err(e) => self.hosts_screen.message = Some(format!("Pairing failed: {e}")),
                }
                self.redraw();
            }
            UserEvent::Woke(name, result) => {
                self.hosts_screen.message = Some(match result {
                    Ok(_) => format!(
                        "Wake sent to {name} ({}). Tap Look again once it has started.",
                        hosts::WAKE_LAN_ONLY
                    ),
                    Err(e) => format!("Could not wake {name}: {e}"),
                });
                self.redraw();
            }
            UserEvent::Connected(result) => {
                if !matches!(self.screen, Screen::Connecting { .. }) {
                    return;
                }
                match result {
                    Ok((connected, app)) => {
                        // Over pinned HTTPS the Host gives its MAC: keep it for Wake.
                        if self
                            .config
                            .remember_mac(&connected.info.unique_id, connected.info.mac.as_deref())
                        {
                            self.save_config();
                        }
                        self.begin_stream(connected, app)
                    }
                    Err(e) => {
                        self.screen = Screen::Hosts;
                        self.hosts_screen.message = Some(format!("Could not connect: {e}"));
                    }
                }
                self.redraw();
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // iOS delivers this in its redraw phase too: a redraw asked for here would be dropped.
        self.redraw_later.begin();
        // The system hid the soft keyboard by itself (Android's back key, iOS's swipe down): the toolbar follows.
        // Reports from outside a Stream (lumen's own text fields) are drained and dropped.
        if soft_keys::PHONE {
            let seen = soft_keys::take_platform_visibility(event_loop);
            if let Screen::Stream(s) = &mut self.screen {
                let mut changed = false;
                for shown in seen {
                    changed |= s.soft_keys.platform_visibility(shown);
                }
                if changed {
                    self.redraw();
                }
            }
        }
        if let Screen::Stream(s) = &self.screen
            && s.soft_keys.keys.soft_keyboard_shown()
        {
            let typed = soft_keys::take_typed(event_loop);
            self.soft_key_typed(typed);
        } else if self.field_keys.shown() {
            // Typed into one of lumen's own text fields: egui takes it in the next frame.
            let typed = soft_keys::take_typed(event_loop);
            if !typed.is_empty() {
                self.field_keys.typed(typed);
                self.redraw();
            }
        } else {
            // Typed while no Stream was up (or after the keyboard was hidden): not for any Host, nor for the
            // next field that takes focus (on Android it waits in the activity's text state).
            soft_keys::take_typed(event_loop);
        }
        if self.field_keys.take_frame_wanted() {
            self.redraw();
        }
        let now = Instant::now();
        // A window that kept its new size long enough: set the Stream up again at that size.
        if let Some(size) = self.resize.poll(now)
            && matches!(self.screen, Screen::Stream(_))
        {
            self.follow_stream(size, format!("Resizing to {}x{}…", size.0, size.1));
        }
        let mut deadline = self.resize.deadline();
        if let Screen::Stream(s) = &self.screen
            && let Some(t) = s.prefix_since
        {
            let show_at = t + overlay::combo_sheet::HOLD;
            if show_at > now {
                deadline = Some(deadline.map_or(show_at, |d| d.min(show_at)));
            } else if !s.sheet_visible {
                self.redraw();
            }
        }
        // The one-time prefix hint: redraw when its time is up, so it goes.
        if let Screen::Stream(s) = &self.screen
            && let Some(t) = s.hint_until
        {
            if t > now {
                deadline = Some(deadline.map_or(t, |d| d.min(t)));
            } else {
                self.redraw();
            }
        }
        // The busy-restart and Portrait notices: redraw when their time is up, so they go.
        if let Screen::Stream(s) = &self.screen
            && let Some(t) = s
                .notice
                .as_ref()
                .and_then(StatusNotice::until)
                .or(s.portrait_notice.until())
        {
            if t > now {
                deadline = Some(deadline.map_or(t, |d| d.min(t)));
            } else {
                self.redraw();
            }
        }
        // A finger held still on the Stream: once it has been long enough, Trackpad mode starts a drag.
        if let Screen::Stream(s) = &mut self.screen {
            set_picture(&mut s.trackpad, self.win.as_ref());
            let result = s.trackpad.tick(now);
            if let Some(at) = s.trackpad.deadline() {
                deadline = Some(deadline.map_or(at, |d| d.min(at)));
            }
            self.send(result.packets);
        }
        event_loop.set_control_flow(match deadline {
            Some(d) => ControlFlow::WaitUntil(d),
            None => ControlFlow::Wait,
        });
        self.redraw_after_frame();
    }
}
