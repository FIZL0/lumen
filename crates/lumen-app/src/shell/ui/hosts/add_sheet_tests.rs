//! The Add a computer sheet: its ways out, what its address field holds and where its text sits, and pictures.

use super::*;
use crate::shell::ui::shots::{PHONE, tap};

/// The Host list on a phone screen, one frame at a time.
struct Phone {
    ctx: egui::Context,
    screen: HostsScreen,
    /// The time, in seconds: a press and a release two frames apart are still a tap.
    now: f64,
    /// The texts drawn in the last frame, and where.
    texts: Vec<(String, egui::Rect)>,
}

impl Phone {
    /// With the Add a computer sheet just opened.
    fn with_sheet() -> Phone {
        crate::shell::PHONE_LAYOUT_IN_TEST.set(true);
        let mut phone = Phone {
            ctx: egui::Context::default(),
            screen: HostsScreen::default(),
            now: 0.0,
            texts: Vec::new(),
        };
        phone.frame(vec![]);
        phone.open();
        phone
    }

    fn frame(&mut self, events: Vec<egui::Event>) -> Option<HostsAction> {
        let raw = egui::RawInput {
            time: Some(self.now),
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, PHONE)),
            events,
            ..Default::default()
        };
        self.now += 0.3;
        let mut action = None;
        let mut settings = Settings::default();
        let screen = &mut self.screen;
        let mut out = self
            .ctx
            .run_ui(raw, |ui| action = screen.show(ui, &[], &mut settings));
        self.texts = std::mem::take(&mut out.shapes)
            .into_iter()
            .filter_map(|s| match s.shape {
                egui::Shape::Text(t) => {
                    let rect = t.galley.rect.translate(t.pos.to_vec2());
                    Some((t.galley.text().to_string(), rect))
                }
                _ => None,
            })
            .collect();
        out.drop_without_applying_deltas();
        action
    }

    /// Opens the sheet from the list's own Add by address row.
    fn open(&mut self) {
        let row = self.text("Add by address").center();
        self.frame(tap(row));
        assert!(matches!(self.screen.sheet, Some(Sheet::Add { .. })));
        // The field takes the keyboard, and the sheet moves up for it.
        for _ in 0..3 {
            self.frame(vec![]);
        }
    }

    fn text(&self, text: &str) -> egui::Rect {
        let found = self.texts.iter().find(|(t, _)| t == text);
        found
            .unwrap_or_else(|| panic!("no {text:?} on screen: {:?}", self.texts))
            .1
    }

    fn type_text(&mut self, text: &str) {
        self.frame(vec![egui::Event::Text(text.into())]);
        self.frame(vec![]);
    }

    fn assert_closed_and_empty_when_opened_again(&mut self, how: &str) {
        assert_eq!(self.screen.sheet, None, "{how} closes the sheet");
        self.frame(vec![]);
        self.open();
        assert_eq!(self.screen.address, "", "after {how}");
        self.type_text("new-pc");
        assert_eq!(self.screen.address, "new-pc", "after {how}");
    }
}

fn key(key: egui::Key) -> Vec<egui::Event> {
    vec![egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }]
}

#[test]
fn cancel_is_in_the_bar_and_closes_the_sheet() {
    let mut phone = Phone::with_sheet();
    phone.type_text("desk-pc");
    let cancel = phone.text("Cancel");
    let title = phone.text("Add a computer");
    assert!(cancel.right() < title.left(), "{cancel:?} {title:?}");
    assert!((cancel.center().y - title.center().y).abs() < 3.0);
    // Down and up in frames of their own, as a finger does: the sheet stays where it is in between.
    let mut events = tap(cancel.center());
    let up = events.pop().unwrap();
    assert_eq!(phone.frame(events), None);
    assert_eq!(phone.frame(vec![up]), None);
    phone.assert_closed_and_empty_when_opened_again("Cancel");
}

#[test]
fn escape_back_and_a_tap_beside_close_the_sheet_and_clear_the_address() {
    let beside = egui::pos2(PHONE.x / 2.0, PHONE.y - 4.0);
    for (how, events) in [
        ("Escape", key(egui::Key::Escape)),
        ("Back", key(egui::Key::BrowserBack)),
        ("a tap beside", tap(beside)),
    ] {
        let mut phone = Phone::with_sheet();
        phone.type_text("desk-pc");
        assert_eq!(phone.screen.address, "desk-pc");
        assert_eq!(phone.frame(events), None);
        phone.assert_closed_and_empty_when_opened_again(how);
    }
}

/// A failed Pair comes back to the list with the address kept: it may only need a letter changed.
#[test]
fn after_a_failed_pair_typing_replaces_the_address() {
    let mut phone = Phone::with_sheet();
    phone.type_text("desk-pc");
    let pair = phone.text("Pair").center();
    let want = HostsAction::Pair("desk-pc".into());
    assert_eq!(phone.frame(tap(pair)), Some(want));
    assert_eq!(phone.screen.sheet, None);
    phone.frame(vec![]);
    phone.open();
    assert_eq!(phone.screen.address, "desk-pc");
    phone.type_text("n");
    phone.type_text("ew-pc");
    assert_eq!(phone.screen.address, "new-pc");
}

#[test]
fn the_address_is_centred_in_its_row() {
    let mut phone = Phone::with_sheet();
    phone.type_text("desk-pc");
    let text = phone.text("desk-pc");
    let field = phone.ctx.viewport(|v| {
        v.prev_pass
            .widgets
            .layers()
            .flat_map(|(_, w)| w.iter().map(|w| w.rect))
            .filter(|r| r.contains(text.center()) && r.height() >= look::TARGET - 0.5)
            .min_by(|a, b| a.area().total_cmp(&b.area()))
            .expect("the field")
    });
    assert!(field.height() < 60.0, "{field:?}");
    let off = text.center().y - field.center().y;
    assert!(off.abs() <= 1.5, "{off} points off the middle of {field:?}");
}

/// Pictures of the sheet on a phone, light and dark, with the soft keyboard down and up:
/// `LUMEN_SHOT_DIR=<dir> cargo test -p lumen-app --lib add_sheet_pictures -- --ignored`.
#[test]
#[ignore = "needs a GPU; a look check by eye"]
fn add_sheet_pictures() {
    use crate::shell::ui::shots::{PHONE_INSETS, draw_as, gpu, shot_dir};
    use crate::snapshot::{is_blank, write_png};

    /// An iPhone's keyboard, home indicator included.
    const KEYBOARD: f32 = 336.0;
    let (gpu, dir) = (gpu(), shot_dir());
    let size = egui::vec2(390.0, 844.0);
    let rows = super::tests::sample_rows();
    for (theme_name, theme) in [("light", egui::Theme::Light), ("dark", egui::Theme::Dark)] {
        for (what, address, keyboard) in [
            ("empty", "", false),
            ("typed", "omarchy-desktop", false),
            ("keyboard", "", true),
            ("keyboard-selected", "omarchy-desktop", true),
        ] {
            let mut screen = HostsScreen {
                address: address.into(),
                sheet: Some(Sheet::Add { focused: !keyboard }),
                ..Default::default()
            };
            let mut settings = Settings::default();
            let frames = vec![vec![]; 5];
            let picture = draw_as(&gpu, size, Some(PHONE_INSETS), theme, 2.0, &frames, |ui| {
                screen.show(ui, &rows, &mut settings);
                if keyboard {
                    // Where the phone's own keyboard lies.
                    let mut rect = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
                    rect.min.y = size.y - KEYBOARD;
                    let layer =
                        egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("keyboard"));
                    let painter = ui.ctx().layer_painter(layer).with_clip_rect(rect);
                    painter.rect_filled(rect, 0.0, egui::Color32::from_gray(120));
                    let font = egui::FontId::proportional(17.0);
                    let middle = egui::Align2::CENTER_CENTER;
                    let words = "(the phone's keyboard)";
                    painter.text(rect.center(), middle, words, font, egui::Color32::WHITE);
                }
            });
            assert!(!is_blank(&picture), "{what} is blank");
            let path = dir.join(format!("add-{what}-{theme_name}.png"));
            write_png(&picture, &path).unwrap();
            eprintln!("wrote {}", path.display());
        }
    }
}
