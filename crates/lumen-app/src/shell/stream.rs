//! The Stream's life: setting it up, its session events, setting it up again and ending it.

use std::sync::{Arc, OnceLock};
use std::time::{Instant, SystemTime};

use lumen_input::ComboEngine;
use lumen_proto::displays::HostDisplay;
use lumen_proto::http::App;
use winit::event::WindowEvent;

use super::frames::Sink;
use super::portrait_mode::{explain_portrait, follows_device};
use super::{LumenApp, Screen, Streaming, overlay, soft_keys, touch};
use crate::background::{OnEnd, SessionNow};
use crate::clipboard::{ClipboardMode, ClipboardSync};
use crate::config::AppConfig;
use crate::host_displays::HostDisplays;
use crate::hosts::{self, Connected};
use crate::keymap::HostKeyboard;
use crate::launch_or_resume::HostApp;
use crate::more_settings::{self, CommandChoice};
use crate::permissions::Refused;
use crate::portrait;
use crate::resolution::{Limits, ResizeTracker, SizeChange, auto_bitrate_kbps};
use crate::server_commands::HostCommands;
use crate::session::{
    AfterStream, Session, SessionEvent, StreamRequest, StreamRestarts,
};
use crate::slow_link::SlowLink;
use crate::stats::{self, StatsLevel, StatusNotice};

impl LumenApp {
    /// The refresh rate of the screen the window is on, in thousandths of a hertz, when the platform says it.
    pub(super) fn screen_millihertz(&self) -> Option<u32> {
        self.win
            .as_ref()?
            .window
            .current_monitor()?
            .refresh_rate_millihertz()
    }

    /// Starts (or starts again) the Stream of `s` at `base` (the size from the resolution setting and the
    /// window), turned for Portrait mode or the device's rotation. `after_silence`: the Stream ended because the Host
    /// stopped answering, so it may have lost its Virtual display.
    fn launch_stream(&mut self, s: &mut Streaming, base: (u32, u32), after_silence: bool) {
        self.generation += 1;
        let settings = &self.config.settings;
        let screen_millihertz = self.screen_millihertz();
        let fps = settings.fps.fps(screen_millihertz);
        let virtual_display = settings.virtual_display_for(&s.connected.info.unique_id);
        let strategy = s.strategy(virtual_display);
        let plan = s.portrait.plan(
            base,
            self.window_size(),
            follows_device(),
            strategy,
        );
        let plan = self.uncovered_plan(plan);
        let size = plan.size;
        if let Some(w) = &mut self.win {
            w.gpu.presenter.rotation = plan.rotation;
            w.gpu.presenter.scaling = settings.scaling.mode();
            // A new Stream starts fitted; the same Stream started again keeps its picture zoom.
            w.gpu.presenter.zoom = s.trackpad.zoom();
            w.gpu.presenter.slide = s.trackpad.slide();
        }
        let request = StreamRequest {
            connected: s.connected.clone(),
            app: s.app.clone(),
            width: size.0,
            height: size.1,
            fps,
            bitrate_kbps: s.slow_link.bitrate(if settings.bitrate_kbps > 0 {
                settings.bitrate_kbps
            } else {
                auto_bitrate_kbps(size.0, size.1, fps)
            }),
            codec: settings.codec,
            chroma: settings.chroma,
            virtual_display,
            audio: settings.audio,
            display: s.displays.current().map(str::to_string),
        };
        s.bitrate_kbps = request.bitrate_kbps;
        let sink = Arc::new(Sink {
            generation: self.generation,
            proxy: self.proxy.clone(),
            slot: self.slot.clone(),
        });
        let start = if after_silence { Session::start_after_silence } else { Session::start };
        s.session = Some(start(self.runtime.handle(), request, sink));
        s.generation = self.generation;
        s.size = size;
        s.started = false;
        s.leaving = None;
        s.status = format!("Setting up {}x{}…", size.0, size.1);
        tracing::info!(width = size.0, height = size.1, fps, screen_millihertz, rotation = ?plan.rotation, "setting up the Stream");
        explain_portrait(s, virtual_display, self.window_size());
        self.resize.stream_started(base);
    }

    /// Sets the running Stream up again at `base` (a new window size, or Portrait mode turned on or off).
    pub(super) fn restart_stream(&mut self, base: (u32, u32)) {
        let Screen::Stream(s) = &mut self.screen else {
            return;
        };
        s.restart_at = Some(base);
        // Apollo makes its virtual display when the app starts and keeps its size on `/resume`: end the
        // app so the next `/launch` makes a display of the new size, unless that would close more than the
        // desktop. Other Hosts take the new size on `/resume` (Sunshine sets its display mode when no Stream
        // is active).
        match &s.session {
            Some(session) => {
                let running = s.running_app();
                let change = SizeChange::choose(
                    s.connected.info.kind(),
                    self.config
                        .settings
                        .virtual_display_for(&s.connected.info.unique_id),
                    &s.app,
                    running.as_ref(),
                );
                let line = change.notice(&s.app, running.as_ref().map(|r| r.id));
                if s.shape_notice.update(line.as_deref()) {
                    tracing::info!("the Host's app stays open and keeps the Virtual display's shape");
                }
                if change == SizeChange::Relaunch {
                    session.stop_app(s.app.id);
                } else {
                    session.stop(false);
                }
            }
            None => {
                let Screen::Stream(mut s) = std::mem::replace(&mut self.screen, Screen::Hosts)
                else {
                    unreachable!()
                };
                s.restart_at = None;
                self.launch_stream(&mut s, base, false);
                self.screen = Screen::Stream(s);
            }
        }
    }

    /// The picture stands still because the link is too slow for it: sets the Stream up again at the lower bitrate
    /// [`SlowLink`] gives. The Host's app goes on: the size is the same, so not even Apollo needs a new `/launch`.
    fn lower_bitrate(&mut self) {
        let window = self.window_size();
        let base = self
            .resize
            .current()
            .unwrap_or_else(|| self.resize.initial(window));
        let Screen::Stream(s) = &mut self.screen else {
            return;
        };
        // It is starting again already, at the lower bitrate too.
        let (Some(session), None) = (&s.session, s.restart_at) else {
            return;
        };
        tracing::warn!(
            from_kbps = s.bitrate_kbps,
            to_kbps = s.slow_link.bitrate(s.bitrate_kbps),
            "the picture stands still: the link loses every IDR frame; starting the Stream again at a lower bitrate"
        );
        s.restart_at = Some(base);
        session.stop(false);
        let notice = StatusNotice::slow_link();
        s.status = notice.text().to_string();
        s.notice = Some(notice);
        self.redraw();
    }

    /// iOS: lumen goes to the back. The keys, buttons and latches held are let go now, while the Host still hears it.
    pub(super) fn stream_to_back(&mut self) {
        self.background.left(SystemTime::now());
        if matches!(self.screen, Screen::Stream(_)) && !self.connecting() {
            self.stream_input(&WindowEvent::Focused(false));
        }
    }

    /// iOS: lumen is in the front again. Starts its Stream again, unless it was away too briefly to lose it. The
    /// Host's app goes on: the size is the same, so not even Apollo needs a new `/launch`.
    pub(super) fn stream_to_front(&mut self) {
        let session = match &self.screen {
            Screen::Stream(s) if s.leaving.is_some() => SessionNow::AskedToEnd,
            Screen::Stream(s) if s.session.is_some() => SessionNow::Runs,
            _ => SessionNow::Ended,
        };
        let again = self.background.back(SystemTime::now(), Instant::now(), session);
        if !matches!(self.screen, Screen::Stream(_)) {
            return;
        }
        if !self.connecting() {
            self.stream_input(&WindowEvent::Focused(true));
        }
        if again {
            tracing::info!("back from another app: starting the Stream again");
            self.start_again();
        }
    }

    /// Starts the Stream again as it was, once its session has ended when it still has one.
    fn start_again(&mut self) {
        let window = self.window_size();
        let base = self
            .resize
            .current()
            .unwrap_or_else(|| self.resize.initial(window));
        let Screen::Stream(s) = &mut self.screen else {
            return;
        };
        if let Some(session) = &s.session {
            // With a restart on its way already, that one does.
            if s.restart_at.is_none() {
                s.restart_at = Some(base);
                session.stop(false);
            }
            return;
        }
        let size = s.restart_at.take().unwrap_or(base);
        let Screen::Stream(mut s) = std::mem::replace(&mut self.screen, Screen::Hosts) else {
            unreachable!()
        };
        self.launch_stream(&mut s, size, false);
        self.screen = Screen::Stream(s);
        self.redraw();
    }

    /// Asks for the Host's displays while it streams none of them: during the Stream, Foundation-Sunshine leaves out
    /// the one it streams. The Stream does not wait for the answer, and starts the same without one.
    fn ask_displays_before(&self, connected: &Connected) -> Arc<OnceLock<Vec<HostDisplay>>> {
        let before = Arc::new(OnceLock::new());
        let (client, answer) = (connected.client.clone(), before.clone());
        self.runtime.spawn(async move {
            match client.displays().await {
                Ok(displays) => {
                    tracing::info!(count = displays.len(), "the Host's displays before the Stream");
                    let _ = answer.set(displays);
                }
                Err(e) => tracing::debug!("no display list before the Stream: {e}"),
            }
        });
        before
    }

    pub(super) fn begin_stream(&mut self, connected: Connected, app: App) {
        let host_name = connected.info.hostname.clone();
        let connected_kind = connected.info.kind();
        let host_commands = HostCommands::for_host(&connected.info);
        let refused = Refused::by_host(&connected.info);
        let mut refused_notice = portrait::PortraitNotice::default();
        if let Some(line) = refused.line() {
            tracing::info!("{line}");
            refused_notice.update(Some(&line));
        }
        let clipboard_queue = self.clipboard_worker(connected.client.clone());
        let running = HostApp::running(&connected.info).or_else(|| Some(HostApp::from(&app)));
        let displays_before = self.ask_displays_before(&connected);
        let mut engine = ComboEngine::new(more_settings::with_prefix(
            &self.input.combos,
            self.config.settings.combo_prefix,
        ));
        let command_key = self.config.settings.command_key;
        engine.set_super_sends_ctrl(CommandChoice::HERE && command_key.sends_ctrl());
        let mut s = Box::new(Streaming {
            host_name,
            connected,
            app,
            running,
            session: None,
            generation: 0,
            size: (0, 0),
            started: false,
            restart_at: None,
            leaving: None,
            restarts: StreamRestarts::new(),
            portrait: self.config.settings.portrait,
            displays: HostDisplays::default(),
            displays_before,
            stats: None,
            stats_level: StatsLevel::Off,
            bitrate_kbps: 0,
            slow_link: SlowLink::default(),
            codec_text: String::new(),
            engine,
            keyboard: HostKeyboard::default(),
            mouse: Default::default(),
            scroll: Default::default(),
            prefix_since: None,
            sheet_visible: false,
            hint_until: None,
            notice: None,
            portrait_notice: portrait::PortraitNotice::default(),
            shape_notice: portrait::PortraitNotice::default(),
            refused,
            refused_notice,
            soft_keys: soft_keys::SoftKeys::default(),
            status: String::new(),
            trackpad: touch::TouchTrackpad::for_choice(
                self.config.settings.touch,
                self.input.gestures.clone(),
                self.win.as_ref().map_or(1.0, |w| w.window.scale_factor()),
            ),
            edge_menu: false,
            end_confirm: Default::default(),
            clipboard: ClipboardSync::new(ClipboardMode::for_host(
                connected_kind,
                self.config.settings.clipboard_sync,
            ))
            .without(&refused),
            clipboard_queue,
            host_commands,
        });
        self.resize = ResizeTracker::new(self.config.settings.resolution, Limits::default());
        let size = self.resize.initial(self.window_size());
        self.launch_stream(&mut s, size, false);
        self.screen = Screen::Stream(s);
    }

    /// True until the Stream being connected to shows its first picture (or the connect ends).
    pub(super) fn connecting(&self) -> bool {
        self.connect.as_ref().is_some_and(|c| c.waiting())
    }

    /// The first picture shows: the input is the Host's from here.
    pub(super) fn on_first_picture(&mut self) {
        self.keep_awake_for_stream(true);
        // A window in the back takes Input grab when it gets focus.
        let window = self.win.as_ref().map(|w| &w.window);
        if let Some(window) = window.filter(|w| w.has_focus()) {
            let fullscreen = window.fullscreen().is_some();
            self.apply_grab_choice(fullscreen);
        }
    }

    pub(super) fn end_stream(&mut self, message: Option<String>) {
        self.keep_awake_for_stream(false);
        self.set_grab(false);
        if let Some(w) = &self.win {
            // Fullscreen stays as the person left it: the Host list has the Key combo too, and the next Stream and
            // the next run open the same way.
            if let Screen::Stream(s) = &self.screen
                && s.soft_keys.keys.soft_keyboard_shown()
            {
                soft_keys::show(&w.window, false);
            }
        }
        self.screen = Screen::Hosts;
        self.hosts_screen.message = message;
        self.refresh();
        self.redraw();
    }

    /// Frames show which decoder decodes them: the overlay names that one, not the one opened at the start.
    pub(super) fn on_decoded_by(&mut self, generation: u64, decoder: &str) {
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

    pub(super) fn on_session_event(&mut self, generation: u64, event: SessionEvent) {
        if matches!(event, SessionEvent::Ended(_) | SessionEvent::Dropped { .. }) {
            self.on_closed(generation);
        }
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
                // The first Stream ever names the Key combo prefix once.
                if take_hint(&mut self.config, super::phone_layout()) {
                    s.hint_until = Some(Instant::now() + overlay::hint::SHOW_FOR);
                    if let Err(e) = self.store.save(&self.config) {
                        tracing::warn!("could not remember the prefix hint: {e}");
                    }
                }
                // The Host clipboard is reachable once the Stream is up: send it the local text.
                self.send_local_clipboard();
                self.check_running_app();
            }
            SessionEvent::Stats(stats) => {
                s.stats = Some(stats);
                if s.slow_link.window(&stats, s.bitrate_kbps) {
                    self.lower_bitrate();
                }
            }
            // The picture stands still until the Host is back and the Stream starts again: say why.
            SessionEvent::HostStopped => {
                let notice = StatusNotice::link_restart();
                s.status = notice.text().to_string();
                s.notice = Some(notice);
            }
            ended @ (SessionEvent::Ended(_) | SessionEvent::Dropped { .. }) => {
                s.running = s.running_app();
                s.session = None;
                match self.background.on_end(&ended, s.leaving.is_some(), Instant::now()) {
                    OnEnd::Wait => {
                        tracing::info!("the Stream ended in the back; it starts again in the front");
                        return;
                    }
                    OnEnd::StartAgain => {
                        tracing::info!("the Stream ended after a moment in the back; starting it again");
                        self.start_again();
                        return;
                    }
                    OnEnd::AsUsual => {}
                }
                let after = if s.leaving.is_some() {
                    // Whatever asked for a restart meanwhile, or dropped the Stream: the person left it.
                    s.restart_at = None;
                    s.leaving.map(|leave| leave.after(&ended))
                } else {
                    s.restarts.after(&ended, Instant::now())
                };
                let size = match (s.restart_at.take(), after) {
                    (Some(size), _) => Some(size),
                    // The Host dropped the Stream while this computer was too busy: start it again (the app
                    // still runs on the Host, so this is a `/resume`) at the size it had.
                    (None, Some(AfterStream::Restart)) => None,
                    (None, after) => {
                        // Its Host may be off by now: its row shows when it is back.
                        if let Some(after) = &after {
                            let unique_id = &s.connected.info.unique_id;
                            self.look_again.on_stream_end(unique_id, after);
                        }
                        let name = s.host_name.clone();
                        let why = match after {
                            Some(AfterStream::End(why)) => why,
                            _ => None,
                        };
                        if s.connected.client.host_forgot_us() {
                            let unique_id = s.connected.info.unique_id.clone();
                            let ended = format!("Stream with {name} ended: {}", hosts::FORGOT_US);
                            // While lumen connects, the alert says it.
                            let message = why.filter(|_| !self.connecting()).map(|_| ended);
                            self.end_stream(message);
                            self.host_forgot_us(&unique_id);
                            return;
                        }
                        if self.connecting() {
                            self.end_stream(None);
                            self.connect_failed(why.unwrap_or_else(|| {
                                "The Stream ended before its first picture.".into()
                            }));
                            return;
                        }
                        self.end_stream(why.map(|why| {
                            tracing::warn!("the Stream ended: {why}");
                            super::connecting::stream_ended(&name, &why)
                        }));
                        return;
                    }
                };
                let busy_drop = size.is_none();
                // Whatever size it starts again at: a resize may have come while the Host was silent.
                let host_silent = matches!(ended, SessionEvent::Dropped { stalled }
                    if !crate::session::dropped_while_busy(stalled));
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
                self.launch_stream(&mut s, size, host_silent);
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
    pub(super) fn switch_display(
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
        if let Some(before) = s.displays_before.get() {
            s.displays.listed_before_stream(before);
        }
        let Some(next) = s.displays.next(&displays) else {
            s.status = "The Host has only one display".into();
            self.redraw();
            return;
        };
        tracing::info!(display = %next.name, "switching the Host display");
        s.status = format!("Switching to {}…", next.name);
        // Leave the app running, so the Stream comes back with `/resume`, which takes the display too. After a
        // `/cancel` Foundation-Sunshine is still ending the app when the new Stream comes, and ends that as well.
        match &s.session {
            Some(session) => {
                s.restart_at = Some(base);
                session.stop(false);
            }
            None => self.restart_stream(base),
        }
        self.redraw();
    }
}

/// Whether this Stream names the Key combo prefix: the first one ever, and only then is the hint used up. Never
/// in the Phone layout or on a phone: those Streams are driven by touch, and the prefix needs a hardware keyboard.
fn take_hint(config: &mut AppConfig, phone_layout: bool) -> bool {
    !phone_layout && config.take_prefix_hint()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_phone_layout_neither_shows_the_prefix_hint_nor_uses_it_up() {
        let mut config = AppConfig::default();
        assert!(!take_hint(&mut config, true));
        assert!(take_hint(&mut config, false), "a later desktop Stream still shows it");
        assert!(!take_hint(&mut config, false));
    }
}
