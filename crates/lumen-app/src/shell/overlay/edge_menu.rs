//! The edge menu on the phone Stream screen (option A of docs/ux.md): a swipe in from the left edge
//! ([`crate::shell::touch::EdgeSwipe`]) opens a panel against that edge, in the look of an iOS 5 action sheet,
//! with lumen's actions (end the Stream, next display, stats, paste as typing, Ctrl+Alt+Del, portrait) and the
//! person's Host key combos. A tap on one runs it and closes the menu (End Stream asks first:
//! [`super::end_confirm`]); Cancel or a tap beside the panel closes it.

use lumen_input::Action;

use crate::host_combos::HostCombo;
use crate::mobile_keys::MoreKey;
use crate::permissions::Refused;
use crate::server_commands::{self, HostCommands};
use crate::shell::ui::look::{
    self,
    ios5::{self, Gloss},
};
use crate::soft_keyboard::toolbar_bottom;

/// What the person did with the edge menu in this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeMenuTap {
    /// Run this action; the menu closes.
    Run(Action),
    /// Send the person's Host key combo with this number; the menu closes.
    HostCombo(usize),
    /// A tap in the Host commands part: ask about one, run it (the menu closes) or go back.
    HostCommand(server_commands::Tap),
    /// Tapped Cancel or beside the panel: close the menu.
    Close,
}

/// The space between the rows and Cancel, in points.
const GAP: f32 = 8.0;

/// The menu's actions, in order. Input grab and fullscreen mean nothing on a phone. Every action is here
/// whether or not the person's bindings give it a Key combo.
pub fn actions() -> Vec<Action> {
    Action::ALL
        .into_iter()
        .filter(|a| !matches!(a, Action::ToggleGrab | Action::ToggleFullscreen))
        .collect()
}

/// A row's label: the ⋯ panel's name for the action.
pub fn label(action: Action) -> String {
    MoreKey::Combo(action).label()
}

/// Draws the open menu, with the person's Host key combos and the Host's commands (Apollo) under lumen's actions: what was tapped in this frame,
/// if anything. Its rows and Cancel end at the top of a soft keyboard `keyboard` points high now (0 when hidden);
/// rows that do not fit scroll, and Cancel stays at the bottom. What the Host refuses this Client stands under the title, and an action it refuses
/// is grey and takes no tap. While a Host command's question is open, the menu shows only the question.
pub fn show(
    ctx: &egui::Context,
    keyboard: f32,
    combos: &[HostCombo],
    host_commands: &HostCommands,
    refused: &Refused,
) -> Option<EdgeMenuTap> {
    // The soft keyboard covers what is under its top, and the system draws it over lumen.
    let mut safe = ctx.content_rect();
    safe.max.y = toolbar_bottom(ctx.viewport_rect().bottom(), safe.bottom(), keyboard);
    let id = egui::Id::unique("lumen-edge-menu");
    let (beside, tap) = ios5::left_panel(ctx, id, safe, |ui, height| {
        let top = ui.cursor().top();
        if host_commands.asking.is_some() {
            // A long name takes lines enough to push the answers off a phone held sideways.
            return egui::ScrollArea::vertical()
                .id_salt("question")
                .max_height(height)
                .min_scrolled_height(height)
                .show(ui, |ui| host_commands.edge_menu(ui, 1))
                .inner
                .map(EdgeMenuTap::HostCommand);
        }
        let mut tap = None;
        ios5::action_title(ui, "lumen");
        // The rows can be more than fit: they scroll, and Cancel stays at the bottom, near the thumb.
        let title = ui.cursor().top() - top;
        let rows = (height - title - GAP - look::TARGET).max(look::TARGET);
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .max_height(rows)
            .min_scrolled_height(rows)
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
                if let Some(i) = ios5::glossy_grid(ui, 1, &buttons) {
                    tap = Some(EdgeMenuTap::Run(actions[i]));
                }
                if !combos.is_empty() {
                    ui.add_space(4.0);
                    ios5::action_title(ui, "Host key combos");
                    let titles: Vec<String> = combos.iter().map(HostCombo::title).collect();
                    let buttons: Vec<_> =
                        titles.iter().map(|t| (t.as_str(), Gloss::Light)).collect();
                    if let Some(i) = ios5::glossy_grid(ui, 1, &buttons) {
                        tap = Some(EdgeMenuTap::HostCombo(i));
                    }
                }
                if let Some(t) = host_commands.edge_menu(ui, 1) {
                    tap = Some(EdgeMenuTap::HostCommand(t));
                }
            });
        ui.add_space(GAP);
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
    use lumen_input::Key;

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
            got = show(ui.ctx(), 0.0, &[], &HostCommands::default(), refused)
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
                Action::SendCtrlAltDel,
                Action::TogglePortrait,
                Action::FitPicture,
            ]
        );
        assert_eq!(label(Action::Quit), "End Stream");
    }

    /// What a tap gives on each place of the menu, from the bottom of the screen up, repeats left out.
    fn taps_from_the_bottom(refused: &Refused) -> Vec<Option<EdgeMenuTap>> {
        let ctx = egui::Context::default();
        // Until it has slid in (a frame is 1/60 s here).
        for _ in 0..30 {
            frame(&ctx, refused, vec![]);
        }
        // From the bottom up: Cancel, then the actions from last to first.
        let mut seen = Vec::new();
        for y in (0..SCREEN.y as i32).rev().step_by(11) {
            let tap = tap_at(&ctx, refused, egui::pos2(150.0, y as f32));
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
        let off =
            [Action::PasteAsTyping, Action::SendCtrlAltDel].map(|a| Some(EdgeMenuTap::Run(a)));
        assert!(off.iter().all(|t| all.contains(t)));
        let want: Vec<_> = all.into_iter().filter(|t| !off.contains(t)).collect();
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
        // Between the buttons and over them the panel takes the tap: nothing closes the menu there.
        assert_eq!(seen, want);
        let ctx = egui::Context::default();
        for _ in 0..30 {
            frame(&ctx, &Refused::default(), vec![]);
        }
        for y in [20.0, 400.0, 830.0] {
            let tap = |x| tap_at(&ctx, &Refused::default(), egui::pos2(x, y));
            assert_eq!(tap(310.0), Some(EdgeMenuTap::Close), "beside, at {y}");
            assert_eq!(tap(5.0), None, "the panel's own edge, at {y}");
        }
    }

    #[test]
    fn under_reduce_motion_it_is_in_place_at_once() {
        for reduced in [false, true] {
            let ctx = egui::Context::default();
            look::motion::set_reduced(&ctx, reduced);
            // egui only measures the panel in its first frame, so the second is the first that shows it.
            frame(&ctx, &Refused::default(), vec![]);
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SCREEN)),
                ..Default::default()
            };
            let mut out = ctx.run_ui(raw, |ui| {
                show(
                    ui.ctx(),
                    0.0,
                    &[],
                    &HostCommands::default(),
                    &Refused::default(),
                );
            });
            out.textures_delta.clear();
            let panel = crate::shell::phone_shots::panel(&out).expect("the panel");
            assert_eq!(panel.right() == 300.0, reduced, "{panel:?}");
        }
    }

    /// The menu comes in under the finger that opened it: lifting that finger over a row runs nothing.
    #[test]
    fn the_swipe_that_opens_it_taps_nothing() {
        let ctx = egui::Context::default();
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        let raw = |events| egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SCREEN)),
            events,
            ..Default::default()
        };
        for y in (10..SCREEN.y as i32).step_by(15) {
            let from = egui::pos2(5.0, y as f32);
            let to = egui::pos2(60.0, y as f32);
            for events in [
                vec![egui::Event::PointerMoved(from), button(from, true)],
                vec![egui::Event::PointerMoved(to)],
            ] {
                ctx.run_ui(raw(events), |_| {}).textures_delta.clear();
            }
            for _ in 0..30 {
                assert_eq!(frame(&ctx, &Refused::default(), vec![]), None);
            }
            let lift = vec![button(to, false), egui::Event::PointerGone];
            assert_eq!(frame(&ctx, &Refused::default(), lift), None, "at {y}");
        }
    }

    /// The menu on a phone whose soft keyboard is `keyboard` points high, under a finger.
    struct OverKeyboard {
        ctx: egui::Context,
        size: egui::Vec2,
        insets: egui::epaint::MarginF32,
        keyboard: f32,
        combos: Vec<HostCombo>,
        commands: HostCommands,
    }

    impl OverKeyboard {
        fn frame(&self, events: Vec<egui::Event>) -> (Option<EdgeMenuTap>, egui::FullOutput) {
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, self.size)),
                safe_area_insets: Some(egui::SafeAreaInsets(self.insets)),
                events,
                ..Default::default()
            };
            let mut tap = None;
            let mut out = self.ctx.run_ui(raw, |ui| {
                tap = show(
                    ui.ctx(),
                    self.keyboard,
                    &self.combos,
                    &self.commands,
                    &Refused::default(),
                );
            });
            out.textures_delta.clear();
            (tap, out)
        }

        /// Where Cancel, the menu's lowest button, ends.
        fn cancel_bottom(&self) -> f32 {
            crate::shell::phone_shots::painted(&self.frame(vec![]).1)
                .iter()
                .find(|(text, _)| text == "Cancel")
                .map(|(_, rect)| rect.center().y + look::TARGET / 2.0)
                .expect("Cancel")
        }

        fn tap(&self, at: egui::Pos2) -> Option<EdgeMenuTap> {
            self.finger(at, at)
        }

        /// A finger down at `from` that goes to `to`, rests there and lifts: what it tapped. As on a phone, each
        /// step comes as a touch and as the pointer; without the touch egui does not scroll under a finger.
        fn finger(&self, from: egui::Pos2, to: egui::Pos2) -> Option<EdgeMenuTap> {
            let button = |pos, pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            let touch = |pos, phase| egui::Event::Touch {
                device_id: egui::TouchDeviceId(0),
                id: egui::TouchId(0),
                phase,
                pos,
                force: None,
            };
            use egui::TouchPhase::{End, Move, Start};
            let mut steps = vec![vec![
                touch(from, Start),
                egui::Event::PointerMoved(from),
                button(from, true),
            ]];
            if from != to {
                for i in 1..=10 {
                    let at = from.lerp(to, i as f32 / 10.0);
                    steps.push(vec![touch(at, Move), egui::Event::PointerMoved(at)]);
                }
                // Rested, so the rows do not fly on.
                steps.extend(vec![vec![]; 20]);
            }
            steps.push(vec![touch(to, End), button(to, false)]);
            steps.push(vec![egui::Event::PointerGone]);
            steps
                .into_iter()
                .fold(None, |tap, events| tap.or(self.frame(events).0))
        }

        /// Everything a finger can tap above the keyboard, dragging the rows up to see them all.
        fn reached(&self) -> Vec<EdgeMenuTap> {
            // Until it has slid in.
            for _ in 0..30 {
                self.frame(vec![]);
            }
            let top = self.size.y - self.keyboard;
            let mut seen = Vec::new();
            for _ in 0..20 {
                for y in (4..top as i32).step_by(20) {
                    if let Some(tap) = self.tap(egui::pos2(180.0, y as f32))
                        && !seen.contains(&tap)
                    {
                        seen.push(tap);
                    }
                }
                // Drag from just above Cancel.
                let from = egui::pos2(180.0, top - 80.0);
                self.finger(from, from - egui::vec2(0.0, 40.0));
            }
            seen
        }
    }

    /// A phone with the iPhone 15 Pro's safe area, upright and sideways, its soft keyboard up, with an Apollo Host's commands.
    fn over_keyboard(asking: Option<u8>) -> [(&'static str, OverKeyboard); 2] {
        let commands = || {
            let mut all = HostCommands::new(
                // The long one takes lines enough to push its question's answers under the keyboard.
                [
                    "Lock screen",
                    "Sleep until somebody presses the power button of the computer again",
                ]
                .iter()
                .zip(0..)
                .map(|(name, index)| lumen_proto::server_commands::HostCommand {
                    index,
                    name: name.to_string(),
                })
                .collect(),
            );
            all.asking = asking;
            all
        };
        let phone = |size, side, top, bottom, keyboard| OverKeyboard {
            ctx: egui::Context::default(),
            size,
            insets: egui::epaint::MarginF32 {
                left: side,
                right: side,
                top,
                bottom,
            },
            keyboard,
            combos: [Key::D, Key::E]
                .map(|key| HostCombo {
                    key: Some(key),
                    ..Default::default()
                })
                .to_vec(),
            commands: commands(),
        };
        [
            (
                "upright",
                phone(egui::vec2(390.0, 844.0), 0.0, 59.0, 34.0, 336.0),
            ),
            (
                "sideways",
                phone(egui::vec2(844.0, 390.0), 59.0, 0.0, 21.0, 209.0),
            ),
        ]
    }

    #[test]
    fn every_button_can_be_reached_above_the_soft_keyboard() {
        for (hold, phone) in over_keyboard(None) {
            let seen = phone.reached();
            let mut want: Vec<_> = actions().into_iter().map(EdgeMenuTap::Run).collect();
            want.extend([0, 1].map(EdgeMenuTap::HostCombo));
            want.extend([0, 1].map(|i| EdgeMenuTap::HostCommand(server_commands::Tap::Ask(i))));
            let missed: Vec<_> = want.iter().filter(|t| !seen.contains(t)).collect();
            assert!(missed.is_empty(), "{hold}: behind the keyboard: {missed:?}");
            let top = phone.size.y - phone.keyboard;
            let cancel = phone.cancel_bottom();
            assert!(
                cancel <= top,
                "{hold}: Cancel ends at {cancel}, the keyboard starts at {top}"
            );
        }
    }

    #[test]
    fn a_host_commands_question_stays_above_the_soft_keyboard() {
        use server_commands::Tap;
        for (hold, phone) in over_keyboard(Some(1)) {
            let seen = phone.reached();
            for tap in [Tap::Run(1), Tap::Back] {
                let tap = EdgeMenuTap::HostCommand(tap);
                assert!(seen.contains(&tap), "{hold}: behind the keyboard: {tap:?}");
            }
        }
    }
}
