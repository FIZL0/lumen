//! Portrait mode in the running Stream: turning it on or off, following a turn, and saying why not.

use super::{LumenApp, Screen, Streaming};
use crate::launch_or_resume::HostApp;
use crate::portrait::{self, Orientation, Strategy, StreamPlan};
use crate::uncovered;

/// Says once a Stream why Portrait mode has no tall desktop on this Host, or takes that back when the Stream is
/// no longer wanted tall ([`portrait::PortraitNotice`]).
pub(super) fn explain_portrait(s: &mut Streaming, virtual_display: bool, window: (u32, u32)) {
    let wanted = s.portrait.orientation(window);
    let reason = portrait::no_tall_desktop_reason(&s.connected.info, virtual_display, wanted);
    if s.portrait_notice.update(reason) {
        tracing::info!("{}", reason.unwrap_or_default());
    }
}

/// Whether the Stream takes the window's shape, as a phone's does when it turns: on phones and in the Phone layout.
pub(super) fn follows_device() -> bool {
    portrait::follows_device() || super::phone_layout()
}

impl Streaming {
    /// The app that runs on the Host (`None`: not known). While the session is still setting up this is a guess: the
    /// app that ran before it, else the one lumen launches. The session closes an app only when it knows which one
    /// runs.
    pub(super) fn running_app(&self) -> Option<HostApp> {
        self.session
            .as_ref()
            .and_then(|session| session.running_app())
            .unwrap_or_else(|| self.running.clone())
    }

    /// How this Stream gets a tall picture, with lumen's Virtual display setting on or off for its Host.
    pub(super) fn strategy(&self, virtual_display: bool) -> Strategy {
        let running = self.running_app();
        Strategy::for_app(&self.connected.info, virtual_display, &self.app, running.as_ref())
    }
}

impl LumenApp {
    /// `plan` for the part of the window that the bars over it leave free, as last drawn ([`uncovered::plan`]).
    pub(super) fn uncovered_plan(&self, plan: StreamPlan) -> StreamPlan {
        let rows = self.win.as_ref().and_then(|w| w.gpu.presenter.clear.clone());
        uncovered::plan(plan, self.config.settings.resolution, self.window_size(), rows)
    }

    /// Follows a new `base` size or orientation (a window resize, a turned phone, Portrait mode turned on or
    /// off): when the size to ask the Host for stays the same (a Host that cannot turn its display), only the
    /// picture turns; otherwise the Stream is set up again, with `status` shown meanwhile.
    pub(super) fn follow_stream(&mut self, base: (u32, u32), status: String) {
        let window = self.window_size();
        let Screen::Stream(s) = &self.screen else {
            return;
        };
        let virtual_display = self
            .config
            .settings
            .virtual_display_for(&s.connected.info.unique_id);
        let plan = s.portrait.plan(
            base,
            window,
            follows_device(),
            s.strategy(virtual_display),
        );
        let plan = self.uncovered_plan(plan);
        let Screen::Stream(s) = &mut self.screen else {
            return;
        };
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

    /// The Stream started, so its session knows which app runs. When that is not the one the size was picked for
    /// (another app closed meanwhile, and the Host launched the one asked for), picks the size again.
    pub(super) fn check_running_app(&mut self) {
        let Screen::Stream(s) = &self.screen else {
            return;
        };
        if s.restart_at.is_some() || s.running_app() == s.running {
            return;
        }
        if let Some(base) = self.resize.current() {
            let status = s.status.clone();
            self.follow_stream(base, status);
        }
    }

    /// The Portrait mode Key combo.
    pub(super) fn toggle_portrait(&mut self) {
        let window = self.window_size();
        let base = self
            .resize
            .current()
            .unwrap_or_else(|| self.resize.initial(window));
        if let Screen::Stream(s) = &mut self.screen {
            let strategy = s.strategy(
                self.config
                    .settings
                    .virtual_display_for(&s.connected.info.unique_id),
            );
            let phone = follows_device();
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
