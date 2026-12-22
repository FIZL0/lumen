//! The End confirm on the phone Stream screen: End Stream in the Edge menu does not end the Stream at once, it opens
//! a small iOS 5 alert, "End the Stream?", with End (red) and Cancel as its last button. End ends the Stream; Cancel,
//! a tap beside it, Escape or Back go back to the Stream untouched. A desktop Key combo for End Stream does not come
//! here: it ends the Stream at once, as before.

use lumen_input::Action;

use crate::shell::ui::look::ios5::{self, AlertButton};

/// The popup's title.
pub const TITLE: &str = "End the Stream?";
/// The line under the title: ending the Stream also closes the Host's app (`/cancel`).
pub const MESSAGE: &str = "The Host closes the app you are using.";

/// Its buttons, in order: Cancel last.
const BUTTONS: [(&str, AlertButton); 2] =
    [("End", AlertButton::Red), ("Cancel", AlertButton::Cancel)];

/// What the person answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// End the Stream.
    End,
    /// Cancel, a tap beside the popup, Escape or Back: back to the Stream.
    Cancel,
}

/// Whether the End confirm is open on a Stream.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct EndConfirm {
    open: bool,
}

impl EndConfirm {
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// An action picked in the Edge menu: the one to run now. End Stream runs nothing yet: it opens the popup.
    pub fn edge_menu_action(&mut self, action: Action) -> Option<Action> {
        if action == Action::Quit {
            self.open = true;
            return None;
        }
        Some(action)
    }

    /// The person's answer closes the popup: the action to run then (End ends the Stream, Cancel runs nothing).
    pub fn answer(&mut self, answer: Answer) -> Option<Action> {
        self.open = false;
        (answer == Answer::End).then_some(Action::Quit)
    }
}

/// Draws the open popup in the middle of the safe area: what the person answered in this frame, if anything.
pub fn show(ctx: &egui::Context) -> Option<Answer> {
    let id = egui::Id::unique("lumen-end-confirm");
    let safe = ctx.content_rect();
    let (tapped, beside) = ios5::alert_or_beside(ctx, id, safe, TITLE, MESSAGE, &BUTTONS);
    match tapped {
        Some(0) => Some(Answer::End),
        Some(_) => Some(Answer::Cancel),
        None => beside.then_some(Answer::Cancel),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An upright phone, in points.
    const SCREEN: egui::Vec2 = egui::vec2(390.0, 844.0);

    fn frame(ctx: &egui::Context, events: Vec<egui::Event>) -> (Option<Answer>, egui::FullOutput) {
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SCREEN)),
            events,
            ..Default::default()
        };
        let mut got = None;
        let mut out = ctx.run_ui(raw, |ui| got = show(ui.ctx()));
        out.textures_delta.clear();
        (got, out)
    }

    /// The popup, opened and settled (its pop-in done).
    fn opened() -> egui::Context {
        let ctx = egui::Context::default();
        for _ in 0..30 {
            frame(&ctx, vec![]);
        }
        ctx
    }

    fn tap_at(ctx: &egui::Context, at: egui::Pos2) -> Option<Answer> {
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        [
            vec![egui::Event::PointerMoved(at)],
            vec![button(true)],
            vec![button(false)],
            vec![egui::Event::PointerGone],
        ]
        .into_iter()
        .fold(None, |got, events| got.or(frame(ctx, events).0))
    }

    /// Where the button labelled `text` is drawn.
    fn button(ctx: &egui::Context, text: &str) -> egui::Pos2 {
        crate::shell::phone_shots::painted(&frame(ctx, vec![]).1)
            .iter()
            .find(|(t, _)| t == text)
            .map(|(_, rect)| rect.center())
            .unwrap_or_else(|| panic!("no {text} button"))
    }

    #[test]
    fn end_stream_in_the_edge_menu_opens_it_and_does_not_end_the_stream() {
        let mut confirm = EndConfirm::default();
        assert!(!confirm.is_open());
        assert_eq!(confirm.edge_menu_action(Action::Quit), None);
        assert!(confirm.is_open());
        // The Edge menu's other actions run at once and leave it as it was.
        let mut closed = EndConfirm::default();
        for action in super::super::edge_menu::actions() {
            if action != Action::Quit {
                assert_eq!(closed.edge_menu_action(action), Some(action));
                assert!(!closed.is_open());
            }
        }
    }

    #[test]
    fn end_ends_the_stream_and_cancel_closes_it() {
        let mut confirm = EndConfirm::default();
        confirm.edge_menu_action(Action::Quit);
        assert_eq!(confirm.answer(Answer::End), Some(Action::Quit));
        assert!(!confirm.is_open());
        confirm.edge_menu_action(Action::Quit);
        assert_eq!(confirm.answer(Answer::Cancel), None);
        assert!(!confirm.is_open());
    }

    #[test]
    fn a_tap_on_end_ends_and_on_cancel_or_beside_cancels() {
        let ctx = opened();
        let end = button(&ctx, "End");
        let cancel = button(&ctx, "Cancel");
        // Two buttons sit side by side, Cancel last.
        assert!(cancel.x > end.x, "End at {end:?}, Cancel at {cancel:?}");
        assert_eq!(tap_at(&ctx, end), Some(Answer::End));
        assert_eq!(tap_at(&ctx, cancel), Some(Answer::Cancel));
        for beside in [egui::pos2(20.0, 100.0), egui::pos2(370.0, 800.0)] {
            assert_eq!(tap_at(&ctx, beside), Some(Answer::Cancel), "at {beside:?}");
        }
        // On the popup itself, away from its buttons: nothing.
        let title = button(&ctx, TITLE);
        assert_eq!(tap_at(&ctx, title), None);
    }

    #[test]
    fn escape_or_back_cancels() {
        for key in [egui::Key::Escape, egui::Key::BrowserBack] {
            let ctx = opened();
            let press = egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            };
            assert_eq!(frame(&ctx, vec![press]).0, Some(Answer::Cancel), "{key:?}");
        }
    }

    /// Pictures of the popup over a white and a black Stream, on a phone held upright and sideways, for a look check
    /// by eye: `LUMEN_SHOT_DIR=<dir> cargo test -p lumen-app --lib end_confirm_pictures -- --ignored`.
    #[test]
    #[ignore = "needs a GPU; a look check by eye"]
    fn end_confirm_pictures() {
        use crate::shell::ui::shots::{draw_as, gpu, shot_dir};
        use crate::snapshot::{is_blank, write_png};
        use egui::epaint::MarginF32;
        let insets = |side, top, bottom| MarginF32 {
            left: side,
            right: side,
            top,
            bottom,
        };
        let holds = [
            ("upright", egui::vec2(393.0, 852.0), insets(0.0, 59.0, 34.0)),
            (
                "sideways",
                egui::vec2(852.0, 393.0),
                insets(59.0, 0.0, 21.0),
            ),
        ];
        let gpu = gpu();
        let dir = shot_dir();
        for (hold, size, insets) in holds {
            for (desktop, colour) in [
                ("white", egui::Color32::WHITE),
                ("black", egui::Color32::BLACK),
            ] {
                let frames = vec![vec![]; 30];
                let picture = draw_as(
                    &gpu,
                    size,
                    Some(insets),
                    egui::Theme::Light,
                    2.0,
                    &frames,
                    |ui| {
                        let ctx = ui.ctx().clone();
                        let screen = ctx.viewport_rect();
                        egui::Painter::new(ctx.clone(), egui::LayerId::background(), screen)
                            .rect_filled(screen, 0.0, colour);
                        show(&ctx);
                    },
                );
                let name = format!("end-confirm-{hold}-{desktop}");
                assert!(!is_blank(&picture), "{name} is blank");
                write_png(&picture, &dir.join(format!("{name}.png"))).unwrap();
            }
        }
    }
}
