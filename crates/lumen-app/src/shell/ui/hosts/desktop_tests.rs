//! The Host list in the desktop's look: what clicks, double clicks and keys do in the source list and the pane, its
//! sheets, and pictures.

use super::desktop::Place;
use super::tests::sample_rows;
use super::*;
use crate::shell::phone_shots::painted;
use crate::shell::ui::settings::desktop::Section;
use crate::shell::ui::shots::{input_with, tap};

const WINDOW: egui::Vec2 = egui::vec2(1280.0, 800.0);

/// A desktop window, one frame at a time.
struct Desk {
    ctx: egui::Context,
    screen: HostsScreen,
    settings: Settings,
    rows: Vec<HostRow>,
    size: egui::Vec2,
    now: f64,
    texts: Vec<(String, egui::Rect)>,
}

impl Desk {
    fn new(rows: Vec<HostRow>) -> Desk {
        let mut desk = Desk {
            ctx: egui::Context::default(),
            screen: HostsScreen::default(),
            settings: Settings::default(),
            rows,
            size: WINDOW,
            now: 0.0,
            texts: Vec::new(),
        };
        desk.settle();
        desk
    }

    fn frame(&mut self, events: Vec<egui::Event>) -> Option<HostsAction> {
        // Clicks this far apart are no double click.
        self.now += 1.0;
        let raw = input_with(self.size, None, self.now, events);
        let mut action = None;
        let mut out = self
            .ctx
            .run_ui(raw, |ui| action = self.screen.show(ui, &self.rows, &mut self.settings));
        self.texts = painted(&out);
        std::mem::take(&mut out.textures_delta).clear();
        action
    }

    fn settle(&mut self) {
        for _ in 0..3 {
            assert_eq!(self.frame(vec![]), None);
        }
    }

    /// Every place where `text` is on the screen.
    fn all(&self, text: &str) -> Vec<egui::Rect> {
        let found = self.texts.iter().filter(|(t, _)| t == text);
        let mut found: Vec<egui::Rect> = found.map(|(_, r)| *r).collect();
        // Embossed words are painted twice, a point apart.
        found.dedup_by(|a, b| a.left() == b.left() && (a.top() - b.top()).abs() <= 1.0);
        found
    }

    /// Where `text` is in the source list.
    fn side(&self, text: &str) -> egui::Pos2 {
        let all = self.all(text);
        let at = all.iter().find(|r| r.left() < mac2012::SIDE && r.top() > mac2012::TOOLBAR);
        at.unwrap_or_else(|| panic!("no {text:?} in the source list: {:?}", self.texts))
            .center()
    }

    /// Where the button or words `text` are, right of the source list or in the bars. The last painted is on top.
    fn main(&self, text: &str) -> egui::Pos2 {
        let all = self.all(text);
        let at = all.iter().rfind(|r| r.left() > mac2012::SIDE);
        at.unwrap_or_else(|| panic!("no {text:?} in the pane: {:?}", self.texts))
            .center()
    }

    fn click(&mut self, at: egui::Pos2) -> Option<HostsAction> {
        let action = self.frame(tap(at));
        self.frame(vec![]);
        self.frame(vec![]);
        action
    }

    fn double_click(&mut self, at: egui::Pos2) -> Option<HostsAction> {
        let mut twice = tap(at);
        twice.extend(tap(at));
        self.frame(twice)
    }

    fn key(&mut self, key: egui::Key) -> Option<HostsAction> {
        let press = |pressed| egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let action = self.frame(vec![press(true), press(false)]);
        self.frame(vec![]);
        action
    }

    fn chosen(&self) -> Option<Place> {
        self.screen.desktop.chosen.clone()
    }
}

fn host(name: &str) -> Option<Place> {
    Some(Place::Host(format!("id-{name}")))
}

const FOUND: &str = "a-living-room-pc-with-a-very-long-hostname-indeed";

#[test]
fn a_click_shows_a_host_and_a_double_click_does_what_its_button_does() {
    let mut desk = Desk::new(sample_rows());
    // The first paired Host shows before anything is chosen.
    assert_eq!(desk.all("omarchy-desktop").len(), 2);
    let laptop = desk.side("work-laptop");
    assert_eq!(desk.click(laptop), None);
    assert_eq!(desk.chosen(), host("work-laptop"));
    assert_eq!(desk.all("work-laptop").len(), 2, "in the list and in the pane");
    let wake = HostsAction::Wake("id-work-laptop".into());
    assert_eq!(desk.double_click(laptop), Some(wake.clone()));
    // The pane's button is the Aqua one; the toolbar's Wake does the same.
    let at = desk.main("Wake");
    assert_eq!(desk.click(at), Some(wake.clone()));
    let bar = *desk.all("Wake").iter().find(|r| r.top() < mac2012::TOOLBAR).unwrap();
    assert_eq!(desk.click(bar.center()), Some(wake));

    let corsair = desk.side("omarchy-corsairai");
    let connect = HostsAction::Connect("id-omarchy-corsairai".into());
    assert_eq!(desk.double_click(corsair), Some(connect.clone()));
    desk.settle();
    let at = desk.main("Connect");
    assert_eq!(desk.click(at), Some(connect));
}

#[test]
fn a_found_host_is_paired_from_the_pane() {
    let mut rows = sample_rows();
    rows[3].name = "found".into();
    let mut desk = Desk::new(rows);
    let found = desk.side("found");
    desk.click(found);
    assert_eq!(desk.chosen(), host(FOUND));
    let pair = desk.main("Pair");
    let want = HostsAction::Pair("100.101.102.103:47989".into());
    assert_eq!(desk.click(pair), Some(want));
}

/// The person only connects to a Host here: no app list, no app to pick, and the Host is not asked for its apps.
#[test]
fn there_is_nothing_to_start_an_app_with() {
    let mut desk = Desk::new(sample_rows());
    desk.screen
        .apps
        .insert("id-omarchy-desktop".into(), vec!["Desktop".into(), "Terminal".into()]);
    let first = desk.side("omarchy-desktop");
    assert_eq!(desk.click(first), None);
    for text in ["App", "Apps", "Desktop", "Desktop (default)", "Terminal", "Streams"] {
        assert!(desk.all(text).is_empty(), "{text:?} is on the screen");
    }
    // An App choice made on the phone's screens is still used, so the pane says so and can undo it.
    let id = "id-omarchy-desktop";
    app_choice::set_app(&mut desk.settings, id, Some("Terminal".into()));
    desk.settle();
    assert_eq!(desk.all("Terminal").len(), 1);
    let undo = desk.main("Use Desktop");
    assert_eq!(desk.click(undo), Some(HostsAction::SettingsChanged));
    assert_eq!(app_choice::saved_app(&desk.settings, id), None);
    assert!(desk.all("Terminal").is_empty());
}

#[test]
fn forget_asks_first() {
    let mut desk = Desk::new(sample_rows());
    let minus = egui::pos2(8.0 + 30.0 + 4.0 + 15.0, WINDOW.y - mac2012::STATUS / 2.0);
    assert_eq!(desk.click(minus), None);
    assert_eq!(desk.screen.sheet, Some(Sheet::Forget("id-omarchy-desktop".into())));
    let cancel = desk.main("Cancel");
    assert_eq!(desk.click(cancel), None);
    assert_eq!(desk.screen.sheet, None);
    let button = desk.main("Forget…");
    assert_eq!(desk.click(button), None);
    let forget = desk.main("Forget");
    let want = HostsAction::Forget("id-omarchy-desktop".into());
    assert_eq!(desk.click(forget), Some(want));
    assert_eq!(desk.screen.sheet, None);
}

#[test]
fn a_computer_is_added_by_its_address() {
    let mut desk = Desk::new(vec![]);
    let add = desk.main("Add by address…");
    desk.click(add);
    desk.frame(vec![egui::Event::Text("100.64.1.7".into())]);
    let want = HostsAction::Pair("100.64.1.7".into());
    assert_eq!(desk.key(egui::Key::Enter), Some(want));
    // Its Pair failed: the address is still there, selected. Escape forgets it.
    desk.click(egui::pos2(25.0, mac2012::TOOLBAR / 2.0));
    assert!(matches!(desk.screen.sheet, Some(Sheet::Add { .. })));
    assert_eq!(desk.screen.address, "100.64.1.7");
    desk.key(egui::Key::Escape);
    assert_eq!((desk.screen.sheet.clone(), desk.screen.address.as_str()), (None, ""));
}

#[test]
fn search_leaves_the_hosts_with_those_words() {
    let mut desk = Desk::new(sample_rows());
    desk.click(egui::pos2(WINDOW.x - 60.0, mac2012::TOOLBAR / 2.0));
    desk.frame(vec![egui::Event::Text("LAPTOP".into())]);
    desk.frame(vec![]);
    desk.side("work-laptop");
    assert_eq!(desk.all("omarchy-corsairai").len(), 0);
    // What the pane shows stays.
    assert_eq!(desk.all("omarchy-desktop").len(), 1);
    // The arrows are the field's while it has the keyboard.
    desk.key(egui::Key::ArrowDown);
    assert_eq!(desk.chosen(), None);
}

#[test]
fn the_arrow_keys_go_through_the_source_list() {
    let mut desk = Desk::new(sample_rows());
    for want in [
        host("omarchy-corsairai"),
        host("work-laptop"),
        host(FOUND),
        Some(Place::Settings(Section::Stream)),
        Some(Place::Settings(Section::Keys)),
    ] {
        desk.key(egui::Key::ArrowDown);
        assert_eq!(desk.chosen(), want);
    }
    for _ in 0..9 {
        desk.key(egui::Key::ArrowUp);
    }
    assert_eq!(desk.chosen(), host("omarchy-desktop"));
    // In a list longer than the window, the chosen row comes into view.
    let many = (0..60).map(|i| HostRow {
        name: format!("host-{i}"),
        unique_id: format!("id-host-{i}"),
        ..sample_rows()[0].clone()
    });
    desk.rows = many.collect();
    for _ in 0..50 {
        desk.key(egui::Key::ArrowDown);
    }
    desk.settle();
    let at = desk.side("host-50");
    assert!(at.y < WINDOW.y - mac2012::STATUS, "host-50 is at {at:?}");
}

#[test]
fn a_saved_address_that_does_not_answer_is_not_counted_as_found() {
    let mut rows = sample_rows();
    rows[3].online = false;
    let desk = Desk::new(rows);
    assert_eq!(desk.all("3 computers, 0 found nearby").len(), 1);
}

#[test]
fn every_section_of_the_settings_changes_its_own() {
    let mut desk = Desk::new(sample_rows());
    let gear = egui::pos2(10.0 + 30.0 + 8.0 + 15.0, mac2012::TOOLBAR / 2.0);
    desk.click(gear);
    assert_eq!(desk.chosen(), Some(Place::Settings(Section::Stream)));
    let before = desk.settings.clone();
    for (section, setting) in [
        ("Stream", "Play sound"),
        ("Stream", "HEVC"),
        ("Clipboard", "Clipboard sync"),
        ("Finding computers", "Tailscale"),
    ] {
        let at = desk.side(section);
        desk.click(at);
        let at = desk.main(setting);
        assert_eq!(desk.click(at), Some(HostsAction::SettingsChanged), "{setting}");
    }
    assert_ne!(desk.settings.audio, before.audio);
    assert_eq!(desk.settings.codec, crate::config::CodecChoice::Hevc);
    assert_ne!(desk.settings.clipboard_sync, before.clipboard_sync);
    assert_ne!(desk.settings.discover_tailscale, before.discover_tailscale);
}

#[test]
fn a_pop_up_button_takes_a_choice() {
    let mut desk = Desk::new(sample_rows());
    let button = desk.main("Default (on)");
    desk.click(button);
    let on = desk.main("On");
    assert_eq!(desk.click(on), Some(HostsAction::SettingsChanged));
    let own = desk.settings.virtual_display_hosts.get("id-omarchy-desktop");
    assert_eq!(own, Some(&true));
}

#[test]
fn the_host_key_combos_open_in_the_pane_and_escape_goes_back() {
    let mut desk = Desk::new(sample_rows());
    let keys = desk.side("Keys");
    desk.click(keys);
    let edit = desk.main("Edit…");
    desk.click(edit);
    let add = desk.main("Add a combo");
    desk.click(add);
    desk.main("Save");
    for left in ["Add a combo", "Input grab:"] {
        desk.key(egui::Key::Escape);
        desk.main(left);
    }
}

/// While lumen looks for Hosts, and whatever it finds, the source list stays where it is.
#[test]
fn the_source_list_keeps_its_places_while_searching() {
    let saved = sample_rows()[..3].to_vec();
    let mut desk = Desk::new(saved.clone());
    let nothing = desk.side("Stream");
    assert_eq!(desk.all("None found").len(), 1);
    desk.screen.searching = true;
    desk.frame(vec![]);
    assert_eq!(desk.side("Stream"), nothing);
    desk.screen.searching = false;
    desk.rows = sample_rows();
    desk.settle();
    assert_eq!(desk.side("Stream"), nothing);
}

/// In the smallest window that has this look nothing is cut at the sides, and below it the phone's list shows.
#[test]
fn a_small_window_has_the_phones_screens() {
    let mut desk = Desk::new(sample_rows());
    desk.size = egui::vec2(700.0, 420.0);
    for place in Section::ALL.map(Place::Settings).into_iter().chain(host("work-laptop")) {
        desk.screen.desktop.chosen = Some(place.clone());
        desk.settle();
        for (text, at) in desk.texts.iter().filter(|(text, _)| !text.is_empty()) {
            assert!(at.left() >= 0.0 && at.right() <= 700.0, "{place:?}: {text:?} at {at:?}");
        }
    }
    assert!(!desk.all("MY COMPUTERS").is_empty());
    desk.size.x = 690.0;
    desk.settle();
    assert!(desk.all("MY COMPUTERS").is_empty());
    assert!(!desk.all("My computers").is_empty());
    // Host details open there are the chosen Host once the window is wide again.
    desk.screen.sheet = Some(Sheet::Details("id-work-laptop".into()));
    desk.size = WINDOW;
    desk.settle();
    assert_eq!((desk.chosen(), desk.screen.sheet.clone()), (host("work-laptop"), None));
}

/// Pictures of every place and sheet, light and dark, for a look check by eye:
/// `LUMEN_SHOT_DIR=<dir> cargo test -p lumen-app --lib desktop_pictures -- --ignored`.
#[test]
#[ignore = "needs a GPU; a look check by eye"]
fn desktop_pictures() {
    use crate::shell::ui::host_combos;
    use crate::shell::ui::shots::{draw_as, gpu, shot_dir};
    use crate::snapshot::{is_blank, write_png};
    let (gpu, dir) = (gpu(), shot_dir());
    let key = |name: &str| Place::Host(format!("id-{name}"));
    let settings = Place::Settings;
    let combos = Some(host_combos::Page::List);
    let editing = Some(host_combos::Page::Edit);
    let shots = [
        ("host", Some(key("omarchy-desktop")), None, None),
        ("asleep", Some(key("work-laptop")), None, None),
        // No MAC address to wake it by: Connect is greyed out.
        ("offline", Some(key("work-laptop")), None, None),
        ("found", Some(key(FOUND)), None, None),
        ("add", None, Some(Sheet::Add { focused: false }), None),
        ("forget", None, Some(Sheet::Forget("id-omarchy-desktop".into())), None),
        ("stream", Some(settings(Section::Stream)), None, None),
        ("keys", Some(settings(Section::Keys)), None, None),
        ("combos", Some(settings(Section::Keys)), None, combos),
        ("combo-edit", Some(settings(Section::Keys)), None, editing),
        ("clipboard", Some(settings(Section::Clipboard)), None, None),
        ("finding", Some(settings(Section::Finding)), None, None),
        ("searching", None, None, None),
        ("empty", None, None, None),
    ];
    for (tone, theme) in [("light", egui::Theme::Light), ("dark", egui::Theme::Dark)] {
        for (what, chosen, sheet, page) in shots.clone() {
            let mut screen = HostsScreen {
                sheet,
                searching: what == "searching",
                message: (what == "host").then(|| "Paired with omarchy-desktop".into()),
                ..Default::default()
            };
            screen.desktop.chosen = chosen;
            let rows = match what {
                "empty" => vec![],
                "searching" => sample_rows()[..3].to_vec(),
                "offline" => {
                    let mut rows = sample_rows();
                    rows.iter_mut().for_each(|row| row.mac = None);
                    rows
                }
                _ => sample_rows(),
            };
            let mut settings = Settings {
                bitrate_kbps: 20_000,
                ..Settings::default()
            };
            let size = egui::vec2(1000.0, 640.0);
            let picture = draw_as(&gpu, size, None, theme, 1.0, &vec![vec![]; 4], |ui| {
                host_combos::set_open(ui.ctx(), page);
                screen.show(ui, &rows, &mut settings);
            });
            assert!(!is_blank(&picture), "{what} is blank");
            let path = dir.join(format!("mac-{what}-{tone}.png"));
            write_png(&picture, &path).unwrap();
            eprintln!("wrote {}", path.display());
        }
    }
}
