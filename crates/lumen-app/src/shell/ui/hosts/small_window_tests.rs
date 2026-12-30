//! The Host list in a small window on a computer: it keeps the desktop's look at every size, the source list
//! narrows and then takes turns with the pane, and everything stays in reach. And pictures.

use super::desktop::Place;
use super::desktop_tests::{Desk, host};
use super::tests::sample_rows;
use super::*;
use crate::shell::PHONE_LAYOUT_IN_TEST;
use crate::shell::ui::settings::desktop::Section;
use crate::shell::ui::shots::tap;
use std::collections::BTreeMap;

/// The windows looked at: the first two show the source list or the pane, the others both.
const SIZES: [egui::Vec2; 4] = [
    egui::vec2(400.0, 300.0),
    egui::vec2(500.0, 700.0),
    egui::vec2(699.0, 419.0),
    egui::vec2(1000.0, 700.0),
];

fn in_window(size: egui::Vec2) -> Desk {
    let mut desk = Desk::new(sample_rows());
    desk.size = size;
    desk.settle();
    desk
}

impl Desk {
    fn has(&self, text: &str) -> bool {
        !self.all(text).is_empty()
    }

    /// What can be read or clicked now, by name, and whether all of it shows.
    fn in_sight(&self) -> Vec<(String, bool)> {
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, self.size).expand(0.5);
        let texts = self.clips.iter().filter(|(text, ..)| !text.trim().is_empty());
        let texts = texts.map(|(text, at, clip)| {
            let clip = clip.intersect(window).expand(0.5);
            (format!("{text:?}"), clip.contains_rect(*at))
        });
        let buttons: Vec<(String, bool)> = self.ctx.viewport(|v| {
            let all = v.prev_pass.widgets.layers().flat_map(|(_, w)| w.iter());
            all.filter(|w| w.sense.senses_click() && w.rect.is_positive())
                .map(|w| (format!("{:?}", w.id), w.interact_rect.expand(0.5).contains_rect(w.rect)))
                .collect()
        });
        texts.chain(buttons).collect()
    }

    /// Scrolls through what lies under `at` from top to bottom: every text and button shows whole at some point.
    fn assert_all_in_reach(&mut self, at: egui::Pos2, what: &str) {
        let mut shown = BTreeMap::new();
        self.frame(vec![egui::Event::PointerMoved(at)]);
        for _ in 0..40 {
            for (name, whole) in self.in_sight() {
                *shown.entry(name).or_insert(false) |= whole;
            }
            self.frame(vec![egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -30.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                modifiers: egui::Modifiers::NONE,
            }]);
            self.frame(vec![]);
        }
        let cut: Vec<_> = shown.iter().filter(|(_, whole)| !**whole).collect();
        assert!(cut.is_empty(), "{what} at {:?}: cut off: {cut:?}", self.size);
    }

    /// Nothing in the toolbar or the status bar lies on something else there.
    fn assert_bars_do_not_overlap(&self, what: &str) {
        let bars = |r: &egui::Rect| r.bottom() <= mac2012::TOOLBAR || r.top() >= self.size.y - mac2012::STATUS;
        let mut all: Vec<egui::Rect> = self.ctx.viewport(|v| {
            let all = v.prev_pass.widgets.layers().flat_map(|(_, w)| w.iter());
            all.filter(|w| w.sense.senses_click() && w.interact_rect.is_positive() && bars(&w.interact_rect))
                .map(|w| w.rect)
                .collect()
        });
        // The words between the buttons: those on a button are inside it.
        for (text, at) in self.texts.iter().filter(|(text, at)| text == "lumen" || (bars(at) && text.contains("found nearby"))) {
            assert!(!all.iter().any(|r| r.shrink(0.5).intersects(*at)), "{what}: {text:?} is on a button");
        }
        while let Some(one) = all.pop() {
            let on = all.iter().find(|r| r.shrink(0.5).intersects(one));
            assert_eq!(on, None, "{what} at {:?}: on {one:?}", self.size);
        }
    }

    /// The desktop's look: its status bar's button is there, at the bottom, and none of the phone's titles are.
    fn assert_mac(&self, what: &str) {
        let again = self.all("Look again");
        let low = again.iter().any(|r| r.top() > self.size.y - mac2012::STATUS);
        assert!(low, "{what} at {:?} has not the desktop's look: {:?}", self.size, self.texts);
        assert!(!self.has("My computers"), "{what} at {:?}", self.size);
    }
}

/// B160: the look follows the device. A small window on a computer went back to the phone's.
#[test]
fn a_computer_has_the_desktops_look_at_every_size_with_all_in_reach() {
    for size in SIZES {
        let mut desk = in_window(size);
        desk.assert_mac("the list");
        assert!(desk.has("MY COMPUTERS"));
        desk.assert_bars_do_not_overlap("the list");
        desk.assert_all_in_reach(egui::pos2(60.0, size.y / 2.0), "the list");
        for name in ["omarchy-desktop", "work-laptop"] {
            let mut desk = in_window(size);
            let row = desk.side(name);
            desk.click(row);
            assert_eq!(desk.chosen(), host(name));
            desk.settle();
            desk.assert_mac(name);
            assert!(desk.has("Found by:"), "{name} at {size:?}: {:?}", desk.texts);
            desk.assert_bars_do_not_overlap(name);
            desk.assert_all_in_reach(egui::pos2(size.x - 60.0, size.y / 2.0), name);
        }
    }
}

/// However small the window gets for a Stream, the Host list draws, and nothing is lost when it grows.
#[test]
fn there_is_no_smallest_window() {
    for size in [(1.0, 1.0), (60.0, 40.0), (200.0, 90.0), (260.0, 2000.0), (2000.0, 60.0)] {
        for pane in [false, true] {
            let mut desk = Desk::new(sample_rows());
            if pane {
                let laptop = desk.side("work-laptop");
                desk.click(laptop);
            }
            desk.size = size.into();
            desk.settle();
            assert!(mac2012::fits(&desk.ctx), "{size:?}");
            desk.size = egui::vec2(1000.0, 700.0);
            desk.settle();
            assert_eq!(desk.chosen(), if pane { host("work-laptop") } else { None });
        }
    }
}

#[test]
fn the_source_list_narrows_and_then_takes_turns_with_the_pane() {
    let mut desk = in_window(egui::vec2(1000.0, 700.0));
    let badge = |desk: &Desk| desk.all("Pair").iter().map(|r| r.right()).fold(0.0, f32::max);
    let laptop = desk.side("work-laptop");
    desk.click(laptop);
    let wide = badge(&desk);
    desk.size.x = 650.0;
    desk.settle();
    assert!(badge(&desk) < wide - 20.0, "the list is narrower: {} {wide}", badge(&desk));
    assert!(desk.has("Found by:") && desk.has("MY COMPUTERS"));
    assert!(!desk.has("‹ List"));
    // One at a time: the Host that was chosen, until the button goes back to the list.
    desk.size.x = 500.0;
    desk.settle();
    assert!(desk.has("Found by:") && !desk.has("MY COMPUTERS"));
    assert_eq!(desk.all("work-laptop").len(), 1);
    let back = desk.all("‹ List")[0].center();
    assert_eq!(desk.click(back), None);
    assert!(!desk.has("Found by:") && desk.has("MY COMPUTERS"));
    assert_eq!(desk.chosen(), host("work-laptop"));
    // A setting stays through a resize too, and the gear opens the settings.
    let keys = desk.side("Keys");
    desk.click(keys);
    assert!(desk.has("Input grab:") && !desk.has("MY COMPUTERS"));
    for width in [1000.0, 400.0] {
        desk.size.x = width;
        desk.settle();
        assert_eq!(desk.chosen(), Some(Place::Settings(Section::Keys)));
        assert!(desk.has("Input grab:"), "at {width}");
    }
    let back = desk.all("‹ List")[0].center();
    desk.click(back);
    desk.click(egui::pos2(10.0 + 30.0 + 8.0 + 15.0, mac2012::TOOLBAR / 2.0));
    assert_eq!(desk.chosen(), Some(Place::Settings(Section::Stream)));
    assert!(desk.has("Codec:"));
}

/// A Host chosen with the arrow keys stays in sight too. In the list alone they go through it and it stays.
#[test]
fn the_arrow_keys_choose_a_host_that_stays_while_resizing() {
    let mut desk = in_window(egui::vec2(1000.0, 700.0));
    desk.key(egui::Key::ArrowDown);
    desk.size.x = 500.0;
    desk.settle();
    assert_eq!(desk.chosen(), host("omarchy-corsairai"));
    assert!(desk.has("Found by:"));
    let back = desk.all("‹ List")[0].center();
    desk.click(back);
    desk.key(egui::Key::ArrowDown);
    assert_eq!(desk.chosen(), host("work-laptop"));
    assert!(desk.has("MY COMPUTERS") && !desk.has("Found by:"));
}

/// Beside the source list no setting is cut at the sides.
#[test]
fn the_settings_fit_beside_the_source_list() {
    let mut desk = in_window(egui::vec2(700.0, 420.0));
    for section in Section::ALL {
        desk.screen.desktop.choose(Place::Settings(section));
        desk.settle();
        for (text, at) in desk.texts.iter().filter(|(text, _)| !text.is_empty()) {
            assert!(at.left() >= 0.0 && at.right() <= 700.0, "{section:?}: {text:?} at {at:?}");
        }
    }
}

/// The first click puts the pane where the list was: the second does what the Host's button does, not what is
/// under it in the pane.
#[test]
fn a_double_click_works_where_the_pane_takes_the_lists_place() {
    let connect = HostsAction::Connect("id-omarchy-corsairai".into());
    let wake = HostsAction::Wake("id-work-laptop".into());
    for (name, want) in [("omarchy-corsairai", connect), ("work-laptop", wake)] {
        let mut desk = in_window(egui::vec2(400.0, 300.0));
        let at = desk.side(name);
        assert_eq!(desk.frame_after(0.05, tap(at)), None);
        assert_eq!(desk.frame_after(0.05, vec![]), None);
        assert!(desk.has("Found by:"));
        assert_eq!(desk.frame_after(0.1, tap(at)), Some(want.clone()));
        // Then the pane takes clicks as always.
        desk.settle();
        let button = desk.all(if name == "work-laptop" { "Wake" } else { "Connect" });
        let button = button.iter().rfind(|r| r.top() > mac2012::TOOLBAR).unwrap().center();
        assert_eq!(desk.click(button), Some(want));
    }
}

/// What lumen says (a failed connect, "Paired with …") is on the screen, whichever of the two shows. And a Host
/// that is gone leaves the list, not another Host with its Connect.
#[test]
fn the_list_alone_has_the_message_and_comes_back_when_the_host_is_gone() {
    let mut desk = in_window(egui::vec2(500.0, 700.0));
    desk.screen.message = Some("Paired with work-laptop".into());
    desk.settle();
    assert!(desk.has("MY COMPUTERS") && desk.has("Paired with work-laptop"));
    let laptop = desk.side("work-laptop");
    desk.click(laptop);
    assert!(desk.has("Found by:") && desk.has("Paired with work-laptop"));
    desk.rows.remove(2);
    desk.settle();
    assert!(desk.has("MY COMPUTERS") && !desk.has("Found by:"));
}

/// The UI lab's Phone layout is a phone at any size, and so is a phone or an iPad.
#[test]
fn the_phone_layout_keeps_the_phones_look_in_a_large_window() {
    PHONE_LAYOUT_IN_TEST.set(true);
    let desk = in_window(egui::vec2(1000.0, 700.0));
    assert!(desk.has("My computers") && !desk.has("MY COMPUTERS"));
}

/// Host details open in the UI lab's Phone layout are the chosen Host in its Desktop layout.
#[test]
fn the_phone_layouts_open_details_are_the_chosen_host() {
    PHONE_LAYOUT_IN_TEST.set(true);
    let mut desk = in_window(egui::vec2(393.0, 852.0));
    desk.screen.sheet = Some(Sheet::Details("id-work-laptop".into()));
    PHONE_LAYOUT_IN_TEST.set(false);
    desk.settle();
    assert_eq!((desk.chosen(), desk.screen.sheet.clone()), (host("work-laptop"), None));
    assert!(desk.has("Found by:"));
}

/// Pictures of the list and of a Host's pane at [`SIZES`], light and dark, for a look check by eye:
/// `LUMEN_SHOT_DIR=<dir> cargo test -p lumen-app --lib small_window_pictures -- --ignored`.
#[test]
#[ignore = "needs a GPU; a look check by eye"]
fn small_window_pictures() {
    use crate::shell::ui::shots::{draw_as, gpu, shot_dir};
    use crate::snapshot::{is_blank, write_png};
    let (gpu, dir) = (gpu(), shot_dir());
    let rows = sample_rows();
    let shots = [
        ("list", None),
        ("message", None),
        ("host", host("omarchy-desktop")),
        ("asleep", host("work-laptop")),
        ("settings", Some(Place::Settings(Section::Stream))),
    ];
    for (tone, theme) in [("light", egui::Theme::Light), ("dark", egui::Theme::Dark)] {
        for size in SIZES {
            for (what, chosen) in shots.clone() {
                let mut screen = HostsScreen {
                    message: (what == "message").then(|| "Paired with omarchy-desktop".into()),
                    ..Default::default()
                };
                if let Some(chosen) = chosen {
                    screen.desktop.choose(chosen);
                }
                let mut settings = Settings::default();
                let picture = draw_as(&gpu, size, None, theme, 1.0, &vec![vec![]; 4], |ui| {
                    screen.show(ui, &rows, &mut settings);
                });
                assert!(!is_blank(&picture), "{what} is blank");
                let path = dir.join(format!("small-{}x{}-{what}-{tone}.png", size.x, size.y));
                write_png(&picture, &path).unwrap();
                eprintln!("wrote {}", path.display());
            }
        }
    }
}
