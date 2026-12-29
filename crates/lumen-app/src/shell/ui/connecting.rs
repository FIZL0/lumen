//! Connecting to a Host: iOS 5's dark HUD with the large spinner over the Host list, from the tap on the Host
//! until the Stream's first picture is there, which it then fades into; or an alert when it fails.

use tokio::task::JoinHandle;

use super::look::ios5::{self, AlertButton, Gloss};
use super::look::{self, motion};
use super::transition::{self, Enter, Motion};
use crate::hosts::FORGOT_US;
use crate::shell::overlay::hud;

/// The HUD's width inside its margins.
const WIDTH: f32 = 190.0;

/// What the person tapped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// Give the connect up, or close the alert.
    Cancel,
    /// The alert's: connect to the same Host again.
    TryAgain,
    /// The alert's, when the Host no longer knows this Client: pair with it again.
    Pair,
}

enum State {
    /// No picture yet.
    Waiting,
    /// Why there is no Stream.
    Failed(String),
    /// The Host no longer knows this Client.
    Forgotten,
    /// The first picture is there, and what was over it fades (`None` until the first frame of that).
    Revealing(Option<Motion>),
    Over,
}

/// One connect, from the tap on a Host to its first picture. Dropping it ends its task.
pub struct Connect {
    key: String,
    host: String,
    state: State,
    /// What asks the Host for its Stream.
    task: Option<JoinHandle<()>>,
}

impl Drop for Connect {
    fn drop(&mut self) {
        if let Some(task) = &self.task {
            task.abort();
        }
    }
}

impl Connect {
    /// Connects to the Host saved under `key`, called `host`.
    pub fn new(key: String, host: String) -> Connect {
        Connect {
            key,
            host,
            state: State::Waiting,
            task: None,
        }
    }

    pub fn key(&self) -> &str {
        &self.key
    }

    pub fn set_task(&mut self, task: JoinHandle<()>) {
        self.task = Some(task);
    }

    pub fn has_task(&self) -> bool {
        self.task.is_some()
    }

    /// The HUD is up: there is no picture yet.
    pub fn waiting(&self) -> bool {
        matches!(self.state, State::Waiting)
    }

    /// Everything of it has left the screen.
    pub fn over(&self) -> bool {
        matches!(self.state, State::Over)
    }

    /// It ended without a picture: the alert says `why`, in [`plain_words`].
    pub fn fail(&mut self, why: String) {
        self.state = State::Failed(plain_words(&why).unwrap_or(why));
    }

    /// It ended because the Host no longer knows this Client: the alert says so and offers Pair.
    pub fn fail_forgotten(&mut self) {
        self.state = State::Forgotten;
    }

    /// A picture of the Stream is ready to be shown. True for the first one.
    pub fn first_picture(&mut self) -> bool {
        let first = self.waiting();
        if first {
            self.state = State::Revealing(None);
        }
        first
    }

    /// How much of the Host list covers the Stream in this frame, 0 to 1.
    pub fn cover(&mut self, ctx: &egui::Context) -> f32 {
        let State::Revealing(motion) = &mut self.state else {
            return if self.over() { 0.0 } else { 1.0 };
        };
        let now = ctx.input(|i| i.time);
        let motion = motion.get_or_insert_with(|| Motion::new(1.0, 0.0, now, transition::MOVE));
        if motion::reduced(ctx) || !motion.moving(now) {
            self.state = State::Over;
            return 0.0;
        }
        ctx.request_repaint();
        transition::ease(motion.progress(now))
    }

    /// Draws the HUD or the alert over `ui` (the safe area), and nothing once the picture is there: the HUD then
    /// fades by itself ([`transition::end_frame`]).
    pub fn show(&self, ui: &egui::Ui) -> Option<Answer> {
        match &self.state {
            State::Waiting => connecting_hud(ui, &self.host).then_some(Answer::Cancel),
            State::Failed(why) => {
                failed_alert(ui, &self.host, why, ("Try Again", Answer::TryAgain))
            }
            State::Forgotten => {
                failed_alert(ui, &self.host, FORGOT_US, ("Pair", Answer::Pair))
            }
            State::Revealing(_) | State::Over => None,
        }
    }
}

/// The Host list's message after a Pairing that failed with `why`.
pub fn pairing_failed(why: &str) -> String {
    with_reason("Pairing failed", why)
}

/// The Host list's message after the Stream with `host` ended with `why`.
pub fn stream_ended(host: &str, why: &str) -> String {
    with_reason(&format!("Stream with {host} ended"), why)
}

/// `what` went wrong, and `why` in [`plain_words`] where it has them.
fn with_reason(what: &str, why: &str) -> String {
    match plain_words(why) {
        Some(plain) => format!("{what}. {plain}"),
        None => format!("{what}: {why}"),
    }
}

/// `why` a connect, a Pairing or a Stream failed, as the person reads it: what is wrong and what to do about it.
/// `None` for a reason that has no plain words here: it is shown as it is. The errors reach the shell as text, so
/// this knows them by their words in lumen-proto (`HostError`, `RtspError`); tests/connect_alert.rs and
/// tests/plain_messages.rs make them from those types.
fn plain_words(why: &str) -> Option<String> {
    let codec = why
        .split_once("the Host does not offer the ")
        .and_then(|(_, rest)| rest.strip_suffix(" codec"));
    if let Some(codec) = codec {
        return Some(format!("The computer does not offer {codec}. Set Codec to Auto in Settings."));
    }
    // Apollo's words when this Client lacks the Host permission to launch, or to view what already runs; "Launch
    // Apps" gives both. Its other 403s say something else.
    if why.ends_with("the Host refused the request: 403 Permission denied") {
        let plain = "The computer has not allowed this device to start a Stream. On Apollo's web page, open PIN, \
                     edit this device, turn on Launch Apps and save.";
        return Some(plain.into());
    }
    // Something that shows the wrong certificate did answer.
    let no_answer = why.contains("could not reach the Host") && !why.contains("certificate");
    // A Host that is slow to launch its app was reached just before.
    let launching = why.starts_with("launch: ") || why.starts_with("resume: ");
    let silent = why.contains("the Host did not answer within") && !launching;
    // RTSP's connection broke or was refused: the Host went away after it answered the launch.
    let gone = why.starts_with("RTSP: RTSP ") && why.contains(" failed: ");
    if no_answer || silent || gone {
        let plain = "Cannot reach the computer. Check that it is on and connected to the network, and that \
                     Sunshine or Apollo is running on it.";
        return Some(plain.into());
    }
    None
}

/// The HUD. True when Cancel was tapped, or Escape or Back pressed.
fn connecting_hud(ui: &egui::Ui, host: &str) -> bool {
    let (ctx, safe) = (ui.ctx(), ui.max_rect());
    let id = egui::Id::unique("connecting-hud");
    // It keeps taps from the Host list; one beside the HUD does nothing.
    let _ = look::veil(ctx, id, Enter::Fade, safe, 60);
    let at = (egui::Align2::CENTER_CENTER, safe.center());
    let cancelled = look::over(ctx, id, Enter::Fade, safe, at, |ui| {
        hud::show(ui, 20, |ui| {
            ui.set_width(WIDTH);
            ui.vertical_centered(|ui| {
                ios5::spinner(ui, true);
                ui.add_space(10.0);
                let text = egui::RichText::new(format!("Connecting to {host}"));
                ui.add(egui::Label::new(text.text_style(egui::TextStyle::Heading)).wrap());
                ui.add_space(14.0);
                ios5::glossy(ui, "Cancel", Gloss::Dark).clicked()
            })
            .inner
        })
    });
    cancelled || look::back_pressed(ctx)
}

/// The alert of a failed connect: Cancel, and `other` (its label and what it answers).
fn failed_alert(
    ui: &egui::Ui,
    host: &str,
    why: &str,
    other: (&str, Answer),
) -> Option<Answer> {
    let id = egui::Id::unique("connect-failed");
    let title = format!("Cannot Connect to {host}");
    let buttons = [
        ("Cancel", AlertButton::Cancel),
        (other.0, AlertButton::Plain),
    ];
    ios5::alert(ui, id, ui.max_rect(), &title, why, &buttons).map(|tapped| match tapped {
        0 => Answer::Cancel,
        _ => other.1,
    })
}

/// Pictures of a push halfway, the HUD and the alert, light and dark:
/// `LUMEN_SHOT_DIR=<dir> cargo test -p lumen-app --lib transition_pictures -- --ignored`.
#[cfg(test)]
mod shot {
    use super::*;
    use crate::config::Settings;
    use crate::hosts::HostRow;
    use crate::shell::ui::hosts::HostsScreen;
    use crate::shell::ui::shots::{PHONE, PHONE_INSETS, draw_as, gpu, shot_dir, tap};
    use crate::snapshot::{is_blank, write_png};

    #[test]
    #[ignore = "needs a GPU; a look check by eye"]
    fn transition_pictures() {
        let (gpu, dir) = (gpu(), shot_dir());
        let rows = ["omarchy-desktop", "work-laptop"].map(|name| HostRow {
            name: name.into(),
            unique_id: name.into(),
            addresses: vec!["100.64.1.7:47989".into()],
            route: "Tailscale",
            saved: true,
            paired: true,
            forgot_us: false,
            online: true,
            busy: false,
            mac: None,
        });
        let wide = egui::vec2(1280.0, 800.0);
        for (screen, size, insets) in [("phone", PHONE, Some(PHONE_INSETS)), ("desk", wide, None)] {
            for (name, theme) in [("light", egui::Theme::Light), ("dark", egui::Theme::Dark)] {
                let save = |what: &str, picture| {
                    assert!(!is_blank(&picture), "{what} is blank");
                    write_png(&picture, &dir.join(format!("{what}-{screen}-{name}.png"))).unwrap();
                };
                // Frames are a second apart: the clock given to the slide is slowed to stop it halfway.
                let top = insets.map_or(0.0, |i| i.top);
                let gear = tap(egui::pos2(27.0, top + 22.0));
                for (what, sheet) in [("push", false), ("sheet", true)] {
                    let mut list = HostsScreen::default();
                    let mut settings = Settings::default();
                    let at = if sheet {
                        tap(egui::pos2(size.x - 27.0, top + 22.0))
                    } else {
                        gear.clone()
                    };
                    // A sheet starts in the tap's own frame, a push in the next one.
                    let mut frames = vec![vec![], vec![], at, vec![]];
                    if !sheet {
                        frames.push(vec![]);
                    }
                    let picture = draw_as(&gpu, size, insets, theme, 2.0, &frames, |ui| {
                        transition::slow_down(ui.ctx(), 1.0 / 6.0);
                        list.show(ui, &rows, &mut settings);
                        transition::end_frame(ui.ctx());
                    });
                    save(what, picture);
                }
                for (what, failed) in [("hud", false), ("alert", true)] {
                    let mut list = HostsScreen::default();
                    let mut connect = Connect::new("k".into(), "omarchy-desktop".into());
                    if failed {
                        connect.fail("The Host did not answer in time.".into());
                    }
                    let picture = draw_as(&gpu, size, insets, theme, 2.0, &vec![vec![]; 4], |ui| {
                        list.show_behind(ui, &rows, &Settings::default());
                        connect.show(ui);
                        transition::end_frame(ui.ctx());
                    });
                    save(what, picture);
                }
            }
        }
    }
}
