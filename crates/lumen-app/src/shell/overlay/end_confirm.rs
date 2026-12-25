//! The End confirm on the phone Stream screen: End Stream in the Edge menu does not end the Stream at once, it opens
//! a small iOS 5 alert, "End the Stream?", with End (red) and Cancel as its last button. End ends the Stream; Cancel,
//! a tap beside it, Escape or Back go back to the Stream untouched. A desktop Key combo for End Stream does not come
//! here: it ends the Stream at once, as before. From End (or that Key combo) on, the Ending HUD ([`show_ending`])
//! says the Stream is ending until the Stream screen closes.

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
    /// End was answered: the Stream is ending, and the Ending HUD shows until the Stream screen closes.
    ending: bool,
}

impl EndConfirm {
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// The person answered End: the Stream is ending.
    pub fn ending(&self) -> bool {
        self.ending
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
        self.ending |= answer == Answer::End;
        (answer == Answer::End).then_some(Action::Quit)
    }

    /// After End's action ran: `ended` is false when it ended nothing (no session to end), and then no Ending HUD
    /// waits for a Stream screen that does not close.
    pub fn after_end(&mut self, ended: bool) {
        self.ending &= ended;
    }
}

/// The Stream screen's part of the End confirm in this frame: the Ending HUD once End was answered, or once the
/// Stream was asked to end some other way (`asked_to_end`: End Stream's desktop Key combo, which skips the popup).
pub fn show_over_stream(ctx: &egui::Context, confirm: &EndConfirm, asked_to_end: bool) {
    if confirm.ending() || asked_to_end {
        show_ending(ctx);
    }
}

/// The Ending HUD's line.
pub const ENDING: &str = "Ending the Stream…";

/// The Ending HUD: iOS 5's dark HUD with the large spinner in the middle of the safe area, from the frame after End
/// until the Host has closed the app and the Stream screen closes (`/cancel` can take a few seconds). It shows at once,
/// with no fade, and takes no taps. Not an `egui::Area`: egui draws a new Area only from its second frame (its first
/// is a sizing pass), so its size is measured here and the HUD drawn in place.
pub fn show_ending(ctx: &egui::Context) {
    /// The width inside the HUD's margins, and the margins.
    const WIDTH: f32 = 150.0;
    const MARGIN: i8 = 20;
    /// The large spinner, and the space under it.
    const SPINNER: f32 = 37.0;
    const GAP: f32 = 10.0;
    ios5::install_font(ctx);
    let id = egui::Id::new("lumen-ending-stream");
    let layer = egui::LayerId::new(egui::Order::Foreground, id);
    let safe = ctx.content_rect();
    let line = egui::Painter::new(ctx.clone(), layer, safe).layout(
        ENDING.into(),
        ios5::font(ctx, 18.0, true),
        egui::Color32::WHITE,
        WIDTH,
    );
    let spacing = ctx.global_style().spacing.item_spacing.y;
    let inside = egui::vec2(WIDTH, SPINNER + spacing + GAP + spacing + line.size().y);
    let rect = egui::Rect::from_center_size(
        safe.center(),
        inside + egui::Vec2::splat(2.0 * f32::from(MARGIN)),
    );
    let builder = egui::UiBuilder::new()
        .layer_id(layer)
        .max_rect(rect)
        .sense(egui::Sense::hover());
    let mut ui = egui::Ui::new(ctx.clone(), id, builder);
    // Its rim lies a little outside `rect`.
    ui.set_clip_rect(safe);
    super::hud::show(&mut ui, MARGIN, |ui| {
        ui.set_width(WIDTH);
        ui.vertical_centered(|ui| {
            ios5::spinner(ui, true);
            ui.add_space(GAP);
            let text = egui::RichText::new(ENDING).text_style(egui::TextStyle::Heading);
            ui.add(egui::Label::new(text).wrap());
        });
    });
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

    /// A frame over the Stream as the shell draws it (`draw.rs`): the stats overlay is off (its status line, which
    /// says "Ending the Stream…" too, shows only with stats on), the popup while it asks, the Ending HUD once ending.
    /// The Stream was not asked to end another way.
    fn stream_frame(
        ctx: &egui::Context,
        confirm: &EndConfirm,
        events: Vec<egui::Event>,
    ) -> (Option<Answer>, Vec<String>) {
        stream_frame_asked(ctx, confirm, false, events)
    }

    /// [`stream_frame`], with the shell's `asked_to_end` (set by End Stream's Key combo too).
    fn stream_frame_asked(
        ctx: &egui::Context,
        confirm: &EndConfirm,
        asked_to_end: bool,
        events: Vec<egui::Event>,
    ) -> (Option<Answer>, Vec<String>) {
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SCREEN)),
            events,
            ..Default::default()
        };
        let mut got = None;
        let mut out = ctx.run_ui(raw, |ui| {
            let ctx = ui.ctx();
            crate::shell::overlay::stats::show(
                ctx,
                crate::stats::StatsLevel::Off,
                None,
                ENDING,
                "",
                0,
                true,
                None,
            );
            if confirm.is_open() {
                got = show(ctx);
            }
            show_over_stream(ctx, confirm, asked_to_end);
        });
        out.textures_delta.clear();
        let painted = crate::shell::phone_shots::painted(&out);
        (got, painted.into_iter().map(|(t, _)| t).collect())
    }

    #[test]
    fn answering_end_shows_the_ending_state_on_the_next_frame() {
        let ctx = egui::Context::default();
        let mut confirm = EndConfirm::default();
        confirm.edge_menu_action(Action::Quit);
        for _ in 0..30 {
            stream_frame(&ctx, &confirm, vec![]);
        }
        let end = button(&ctx, "End");
        assert!(!confirm.ending());
        // The tap on End, as in the app: its answer closes the popup at the end of that frame.
        let press = |pressed| egui::Event::PointerButton {
            pos: end,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        let mut answered = None;
        for events in [
            vec![egui::Event::PointerMoved(end)],
            vec![press(true)],
            vec![press(false)],
        ] {
            answered = answered.or(stream_frame(&ctx, &confirm, events).0);
        }
        assert_eq!(answered, Some(Answer::End));
        assert_eq!(confirm.answer(Answer::End), Some(Action::Quit));
        assert!(confirm.ending());
        let (_, painted) = stream_frame(&ctx, &confirm, vec![egui::Event::PointerGone]);
        assert!(
            painted.iter().any(|t| t == ENDING),
            "the next frame does not say the Stream is ending: {painted:?}"
        );
    }

    #[test]
    fn end_that_ended_nothing_shows_no_ending_state() {
        let mut confirm = EndConfirm::default();
        confirm.edge_menu_action(Action::Quit);
        confirm.answer(Answer::End);
        confirm.after_end(true);
        assert!(confirm.ending());
        confirm.after_end(false);
        assert!(!confirm.ending());
    }

    #[test]
    fn end_stream_key_combo_shows_the_ending_state_on_the_next_frame() {
        // End Stream's desktop Key combo ends the Stream at once: the End confirm stays untouched, and the shell
        // only marks the Stream as asked to end.
        let confirm = EndConfirm::default();
        let (_, painted) = stream_frame_asked(&egui::Context::default(), &confirm, true, vec![]);
        assert!(
            painted.iter().any(|t| t == ENDING),
            "the next frame does not say the Stream is ending: {painted:?}"
        );
    }

    #[test]
    fn cancel_shows_no_ending_state() {
        let mut confirm = EndConfirm::default();
        confirm.edge_menu_action(Action::Quit);
        confirm.answer(Answer::Cancel);
        assert!(!confirm.ending());
        let (_, painted) = stream_frame(&egui::Context::default(), &confirm, vec![]);
        assert!(!painted.iter().any(|t| t == ENDING), "{painted:?}");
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
                for (what, ending) in [("end-confirm", false), ("ending-stream", true)] {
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
                            if ending {
                                show_ending(&ctx);
                            } else {
                                show(&ctx);
                            }
                        },
                    );
                    let name = format!("{what}-{hold}-{desktop}");
                    assert!(!is_blank(&picture), "{name} is blank");
                    write_png(&picture, &dir.join(format!("{name}.png"))).unwrap();
                }
            }
        }
    }
}
