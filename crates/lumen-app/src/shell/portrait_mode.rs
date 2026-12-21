//! Portrait mode in the running Stream: turning it on or off, following a turn, and saying why not.

use std::time::Instant;

use super::{LumenApp, Screen, Streaming};
use crate::portrait::{self, Orientation, Strategy};
use crate::stats::StatusNotice;

/// Says once a Stream why Portrait mode has no tall desktop on this Host
/// ([`portrait::no_tall_desktop_reason`]). Before the picture is there, the notice's time starts with it.
pub(super) fn explain_portrait(s: &mut Streaming, virtual_display: bool, window: (u32, u32)) {
    if s.portrait_explained {
        return;
    }
    let wanted = s.portrait.orientation(window);
    let Some(reason) = portrait::no_tall_desktop_reason(&s.connected.info, virtual_display, wanted)
    else {
        return;
    };
    tracing::info!("{reason}");
    let mut notice = StatusNotice::new(reason);
    if s.started {
        notice.picture_back(Instant::now());
    }
    s.notice = Some(notice);
    s.portrait_explained = true;
}

impl LumenApp {
    /// Follows a new `base` size or orientation (a window resize, a turned phone, Portrait mode turned on or
    /// off): when the size to ask the Host for stays the same (a Host that cannot turn its display), only the
    /// picture turns; otherwise the Stream is set up again, with `status` shown meanwhile.
    pub(super) fn follow_stream(&mut self, base: (u32, u32), status: String) {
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
            // Turned to portrait with no new Stream to say it at.
            explain_portrait(s, virtual_display, window);
            self.resize.stream_started(base);
            return;
        }
        s.status = status;
        self.restart_stream(base);
    }

    /// The Portrait mode Key combo.
    pub(super) fn toggle_portrait(&mut self) {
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
            s.portrait = s
                .portrait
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
}
