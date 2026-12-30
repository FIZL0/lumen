//! Draws a frame: the screens, the overlays and what was tapped on them.

use std::sync::atomic::Ordering;
use std::time::Instant;

use winit::window::Theme;

use super::pacing::Pacer;
use super::stream_input::{TOUCH_AS_TRACKPAD, slide_picture};
use super::ui::connecting::Answer;
use super::{
    LumenApp, Screen, field_keys, home_indicator, overlay, pacing, safe_area, screen_time, soft_keys, status_bar,
    system_theme, ui,
};
use crate::leave::Leave;
use crate::stats::StatusNotice;

impl LumenApp {
    /// A Stream's frame arrived ([`Pacer::frame`]), or a held redraw's time is up ([`Pacer::ask`]): draws now where
    /// the platform does that ([`pacing`]), else asks for a redraw.
    pub(super) fn draw_now(&mut self, ask: fn(&mut Pacer, Instant) -> bool) {
        if !pacing::DRAW_ON_ARRIVAL || !matches!(self.screen, Screen::Stream(_)) {
            self.redraw();
        } else if screen_time::may_draw(ask) {
            self.draw();
        } else {
            // The next frame asks again: it may be in time for a free refresh.
            self.slot.signalled.store(false, Ordering::Release);
        }
    }

    pub(super) fn draw(&mut self) {
        // The newest decoded frame, if one came since the last redraw.
        self.slot.signalled.store(false, Ordering::Release);
        let frame = self.slot.frame.lock().unwrap().take();
        let taken = Instant::now();
        let Some(win) = self.win.as_mut() else { return };
        // A frame of another Stream, come late, is not for this screen.
        let generation = match &self.screen {
            Screen::Stream(s) => Some(s.generation),
            _ => None,
        };
        let mut first_picture = false;
        if let Some((of, frame, times)) = frame.filter(|f| Some(f.0) == generation) {
            match win.gpu.upload(&frame) {
                Ok(()) => {
                    if !super::phone_layout() {
                        self.local_cursor.see_frame(of, &frame, taken);
                    }
                    if let Screen::Stream(s) = &mut self.screen
                        && (TOUCH_AS_TRACKPAD || super::phone_layout())
                    {
                        s.trackpad.see_frame(&frame);
                        // A Stream of another size may have moved the part that shows, with its black bars.
                        win.gpu.presenter.zoom = s.trackpad.zoom();
                    }
                    first_picture = self.connect.as_mut().is_some_and(|c| c.first_picture());
                    let new = (times, taken, Instant::now());
                    let old = self.slot.unshown.lock().unwrap().replace(new);
                    if let Some((times, ..)) = old {
                        times.replaced();
                    }
                }
                Err(e) => tracing::warn!("present frame: {e}"),
            }
        }

        // The connecting HUD, over the Host list, stays until the first picture is there to show.
        let waiting = self.connect.as_ref().is_some_and(|c| c.waiting());
        // Every screen change asks for a redraw, so the home indicator follows the screen from here.
        let defer = home_indicator::defers_on(&self.screen) && !waiting;
        win.home_indicator.follow(&win.window, defer);
        let size = win.window.inner_size();
        win.status_bar
            .follow(status_bar::hides(generation.is_some() && !waiting, (size.width, size.height)));

        let mut raw = win.egui.take_egui_input(&win.window);
        raw.events.extend(self.field_keys.take_events());
        if let Some(insets) = safe_area::platform_insets(&win.window) {
            raw.safe_area_insets = Some(insets);
        }
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        if let Some(insets) = super::lab_window::phone_insets() {
            raw.safe_area_insets = Some(insets);
        }
        if soft_keys::PHONE {
            win.gpu.presenter.clear = status_bar::clear_part(
                win.gpu.size(),
                raw.safe_area_insets,
                win.window.scale_factor() as f32,
                status_bar::CLEAR_OF_SIDES,
            );
        }
        if soft_keys::PHONE {
            raw.system_theme = system_theme::of(&win.window).map(|theme| match theme {
                Theme::Light => egui::Theme::Light,
                Theme::Dark => egui::Theme::Dark,
            });
        }
        let mut action = None;
        let mut pair_action = ui::pair::Action::None;
        let mut extra_keys_tap = None;
        let mut edge_menu_tap = None;
        let mut end_confirm_answer = None;
        let mut toolbar = None;
        let mut answer = None;
        let streaming = generation.is_some() && !waiting;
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
                .tick(streaming && s.started && s.notice.is_none(), Instant::now());
            let free = s.notice.is_none() && s.portrait_notice.text().is_none();
            s.shape_notice
                .tick(streaming && s.started && free, Instant::now());
            let free = free && s.shape_notice.text().is_none();
            s.refused_notice
                .tick(streaming && s.started && free, Instant::now());
        }
        let ctx = self.egui_ctx.clone();
        // Screens stay clear of the status bar, the Dynamic Island, cutouts and system bars.
        let output = ctx.run_ui(raw, |ui| {
            safe_area::inside(ui, |ui| match &self.screen {
                // Under the alert of a failed connect.
                Screen::Hosts if self.connect.is_some() => {
                    self.hosts_screen.show_behind(ui, &self.rows, &self.config.settings);
                }
                Screen::Hosts => {
                    action = self
                        .hosts_screen
                        .show(ui, &self.rows, &mut self.config.settings);
                }
                Screen::Pairing {
                    host,
                    address,
                    pin,
                    pin_ready,
                    ..
                } => {
                    // The pairing sheet slides over the Host list.
                    self.hosts_screen.show_behind(ui, &self.rows, &self.config.settings);
                    let pin = match pin {
                        None => ui::pair::Pin::OneTime,
                        Some(pin) if *pin_ready => ui::pair::Pin::Ready(pin),
                        Some(pin) => ui::pair::Pin::Making(pin),
                    };
                    pair_action = ui::pair::show(ui, host, address, pin);
                }
                Screen::Connecting => self.hosts_screen.show_behind(ui, &self.rows, &self.config.settings),
                Screen::Stream(_) if waiting => self.hosts_screen.show_behind(ui, &self.rows, &self.config.settings),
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
                            .or(s.portrait_notice.text())
                            .or(s.shape_notice.text())
                            .or(s.refused_notice.text()),
                    );
                    if s.sheet_visible {
                        overlay::combo_sheet::show(
                            &ctx,
                            s.engine.bindings(),
                            &self.config.settings.host_combos,
                            &s.host_commands,
                            &s.refused,
                        );
                    }
                    // The UI lab can switch to the Phone layout while the hint is up.
                    if s.hint_until.is_some() && !super::phone_layout() {
                        let prefix = overlay::combo_sheet::prefix_text(s.engine.bindings());
                        overlay::hint::show(&ctx, &prefix);
                    }
                    if super::phone_layout() {
                        let (height, sliding) = crate::soft_keyboard::height(Instant::now());
                        if sliding {
                            ctx.request_repaint();
                        }
                        let (tap, rect) = overlay::extra_keys::show(
                            &ctx,
                            &s.soft_keys.keys,
                            s.engine.bindings(),
                            &self.config.settings.host_combos,
                            height,
                            &s.refused,
                        );
                        extra_keys_tap = tap;
                        toolbar = Some(rect);
                        if s.edge_menu && s.end_confirm.is_open() {
                            end_confirm_answer = overlay::end_confirm::show(&ctx);
                        } else if s.edge_menu {
                            edge_menu_tap = overlay::edge_menu::show(
                                &ctx,
                                height,
                                &self.config.settings.host_combos,
                                &s.host_commands,
                                &s.refused,
                            );
                        }
                    }
                    // From End until the Stream screen closes. Disconnect waits for no Host, so it shows none.
                    let ending = s.leaving == Some(Leave::End);
                    overlay::end_confirm::show_over_stream(&ctx, &s.end_confirm, ending);
                }
            });
            if let Some(connect) = &mut self.connect {
                safe_area::inside(ui, |ui| {
                    // The Host list fades from over the first picture.
                    let cover = connect.cover(ui.ctx());
                    if streaming && cover > 0.0 {
                        ui.scope(|ui| {
                            ui.multiply_opacity(cover);
                            self.hosts_screen.show_behind(ui, &self.rows, &self.config.settings);
                        });
                    }
                    answer = connect.show(ui);
                });
            }
            ui::transition::end_frame(ui.ctx());
        });
        if self.connect.as_ref().is_some_and(|c| c.over()) {
            self.connect = None;
        }
        if let Screen::Stream(s) = &mut self.screen {
            s.soft_keys.toolbar = toolbar;
            slide_picture(&mut s.trackpad, win, toolbar, output.pixels_per_point);
        }
        win.egui
            .handle_platform_output(&win.window, output.platform_output.clone());
        self.local_cursor.drawn(&ctx, output.platform_output.cursor_icon);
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
        win.refresh_rate.wanted.drawn(repaint, streaming);
        win.refresh_rate.follow(&win.window);
        let presented = win.gpu.render(streaming, &ctx, output, ppp);
        if presented && streaming {
            let shown = self.slot.unshown.lock().unwrap().take();
            if let Some((times, taken, uploaded)) = shown {
                let presented = Instant::now();
                times.presented(taken, uploaded, presented);
                screen_time::shows(times, presented);
            }
        }
        if repaint && self.redraw_later.ask() {
            win.window.request_redraw();
        }

        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        self.lab_after_draw();
        if first_picture {
            self.on_first_picture();
        }
        match answer {
            Some(Answer::Cancel) => self.cancel_connect(),
            Some(Answer::TryAgain) => {
                if let Some(connect) = self.connect.take() {
                    self.start_connect(connect.key().to_string());
                    self.redraw();
                }
            }
            Some(Answer::Pair) => {
                self.pair_again();
                self.redraw();
            }
            None => {}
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
        if let Some(answer) = end_confirm_answer {
            self.end_confirm_answer(answer);
        }
    }
}
