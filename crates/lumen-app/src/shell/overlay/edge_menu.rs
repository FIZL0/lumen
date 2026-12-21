//! The edge menu on the phone Stream screen (option A of docs/ux.md): a swipe in from the left edge
//! ([`crate::shell::touch::EdgeSwipe`]) opens an iOS 5 action sheet with lumen's actions (end the Stream, next
//! display, stats, paste as typing, portrait). A tap on one runs it and closes the menu; Cancel or a tap beside
//! the sheet closes it.

use lumen_input::Action;

use crate::mobile_keys::MoreKey;
use crate::permissions::Refused;
use crate::server_commands::{self, HostCommands};
use crate::shell::ui::look::{
    self,
    ios5::{self, Gloss},
};

/// What the person did with the edge menu in this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeMenuTap {
    /// Run this action; the menu closes.
    Run(Action),
    /// A tap in the Host commands part: ask about one, run it (the menu closes) or go back.
    HostCommand(server_commands::Tap),
    /// Tapped Cancel or beside the sheet: close the menu.
    Close,
}

/// The most the title, Cancel and the space around them take of the sheet's height, in points.
const AROUND: f32 = 124.0;

/// The menu's actions, in order. Input grab and fullscreen mean nothing on a phone; Ctrl+Alt+Del is left out
/// until the shell can send it. Every action is here whether or not the person's bindings give it a Key combo.
pub fn actions() -> Vec<Action> {
    Action::ALL
        .into_iter()
        .filter(|a| {
            !matches!(
                a,
                Action::ToggleGrab | Action::ToggleFullscreen | Action::SendCtrlAltDel
            )
        })
        .collect()
}

/// A row's label: the ⋯ panel's name for the action.
pub fn label(action: Action) -> String {
    MoreKey::Combo(action).label()
}

/// Draws the open menu, with the Host's commands under lumen's actions (Apollo): what was tapped in this frame,
/// if anything. What the Host refuses this Client stands under the title, and an action it refuses is grey and
/// takes no tap. While a Host command's question is open, the sheet shows only the question.
pub fn show(
    ctx: &egui::Context,
    host_commands: &HostCommands,
    refused: &Refused,
) -> Option<EdgeMenuTap> {
    let safe = ctx.content_rect();
    // A phone held sideways has room for few rows, but for two buttons in each.
    let columns = if safe.width() > safe.height() { 2 } else { 1 };
    let id = egui::Id::unique("lumen-edge-menu");
    let (beside, tap) = ios5::action_panel(ctx, id, safe, |ui| {
        if host_commands.asking.is_some() {
            return host_commands
                .edge_menu(ui, columns)
                .map(EdgeMenuTap::HostCommand);
        }
        let mut tap = None;
        ios5::action_title(ui, "lumen");
        // With a Host's commands the rows can be more than fit: they scroll, and Cancel stays.
        let most = (safe.height() - AROUND).max(look::TARGET);
        egui::ScrollArea::vertical()
            .max_height(most)
            .min_scrolled_height(most)
            .show(ui, |ui| {
                // Among the rows, so that they still fit a phone held sideways.
                if let Some(line) = refused.line() {
                    ios5::action_title(ui, &line);
                }
                let actions = actions();
                let labels: Vec<String> = actions.iter().map(|&a| label(a)).collect();
                let buttons: Vec<_> = actions
                    .iter()
                    .zip(&labels)
                    .map(|(&action, text)| {
                        let gloss = match action {
                            Action::Quit => Gloss::Red,
                            a if refused.refuses(a) => Gloss::Off,
                            _ => Gloss::Light,
                        };
                        (text.as_str(), gloss)
                    })
                    .collect();
                if let Some(i) = ios5::glossy_grid(ui, columns, &buttons) {
                    tap = Some(EdgeMenuTap::Run(actions[i]));
                }
                if let Some(t) = host_commands.edge_menu(ui, columns) {
                    tap = Some(EdgeMenuTap::HostCommand(t));
                }
            });
        ui.add_space(8.0);
        if ios5::glossy(ui, "Cancel", Gloss::Dark).clicked() {
            tap = Some(EdgeMenuTap::Close);
        }
        tap
    });
    tap.or(beside.then_some(EdgeMenuTap::Close))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An upright phone, in points.
    const SCREEN: egui::Vec2 = egui::vec2(390.0, 844.0);

    fn frame(
        ctx: &egui::Context,
        refused: &Refused,
        events: Vec<egui::Event>,
    ) -> Option<EdgeMenuTap> {
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SCREEN)),
            events,
            ..Default::default()
        };
        let mut got = None;
        let mut out = ctx.run_ui(raw, |ui| {
            got = show(ui.ctx(), &HostCommands::default(), refused)
        });
        out.textures_delta.clear();
        got
    }

    fn tap_at(ctx: &egui::Context, refused: &Refused, at: egui::Pos2) -> Option<EdgeMenuTap> {
        let mut tap = None;
        for events in [
            vec![egui::Event::PointerMoved(at)],
            vec![egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Default::default(),
            }],
            vec![egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Default::default(),
            }],
            vec![egui::Event::PointerGone],
        ] {
            tap = tap.or(frame(ctx, refused, events));
        }
        tap
    }

    #[test]
    fn lists_the_phone_actions() {
        assert_eq!(
            actions(),
            [
                Action::Quit,
                Action::NextDisplay,
                Action::ToggleStats,
                Action::PasteAsTyping,
                Action::TogglePortrait,
                Action::FitPicture,
            ]
        );
        assert_eq!(label(Action::Quit), "End Stream");
    }

    /// What a tap gives on each place of the menu, from the bottom of the screen up, repeats left out.
    fn taps_from_the_bottom(refused: &Refused) -> Vec<Option<EdgeMenuTap>> {
        let ctx = egui::Context::default();
        // Until it has slid up (a frame is 1/60 s here).
        for _ in 0..30 {
            frame(&ctx, refused, vec![]);
        }
        // From the bottom up: Cancel, then the actions from last to first, then the dimmed Stream.
        let mut seen = Vec::new();
        for y in (100..SCREEN.y as i32).rev().step_by(11) {
            let tap = tap_at(&ctx, refused, egui::pos2(SCREEN.x / 2.0, y as f32));
            if tap.is_some() && seen.last() != Some(&tap) {
                seen.push(tap);
            }
        }
        seen
    }

    #[test]
    fn a_refused_action_takes_no_tap() {
        let all = taps_from_the_bottom(&Refused::default());
        let refused = Refused {
            keyboard: true,
            ..Default::default()
        };
        let paste = Some(EdgeMenuTap::Run(Action::PasteAsTyping));
        assert!(all.contains(&paste));
        let want: Vec<_> = all.into_iter().filter(|t| *t != paste).collect();
        assert_eq!(taps_from_the_bottom(&refused), want);
    }

    #[test]
    fn a_tap_on_a_button_runs_it_and_cancel_or_beside_closes() {
        let seen = taps_from_the_bottom(&Refused::default());
        let mut want = vec![Some(EdgeMenuTap::Close)];
        want.extend(
            actions()
                .into_iter()
                .rev()
                .map(|a| Some(EdgeMenuTap::Run(a))),
        );
        want.push(Some(EdgeMenuTap::Close));
        assert_eq!(seen, want);
    }
}
