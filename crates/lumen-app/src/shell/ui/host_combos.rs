//! The Settings screen's pages for the person's Host key combos ([`crate::host_combos`]): the list of them, and the
//! page that adds, changes or deletes one. Its keys are tapped, not typed, so it works on a phone, whose soft
//! keyboard has no Super or F4.

use egui::{Align2, Role, Sense, WidgetInfo, vec2};
use lumen_input::{Key, Modifier};

use super::look::{self, Icon, ios5};
use crate::host_combos::{HostCombo, MODIFIERS, key_label};
use crate::shell::soft_keys::PHONE;

/// The most characters in a name: a button's worth.
const NAME_LENGTH: usize = 24;

/// Where a phone's Stream has them. Its "…" is the kit's font's: the raised "⋯" the button is drawn as is in none.
const PHONE_NOTE: &str = "Keys the Host gets together, such as Super+D or Alt+F4. In a Stream they are in the More \
                          keys (the … button over the keyboard) and in the menu a swipe from the left edge opens.";
const DESKTOP_NOTE: &str = "Keys the Host gets together, such as Super+D or Alt+F4. In a Stream, hold the Key combo \
                            prefix to see the digit that sends each.";

/// Which of the pages is open over the Settings screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    /// Every Host key combo, and Add.
    List,
    /// The one being added or changed: the [`Draft`].
    Edit,
}

impl Page {
    pub fn title(self) -> &'static str {
        match self {
            Page::List => "Host key combos",
            Page::Edit => "Host key combo",
        }
    }
}

/// The Host key combo on the [`Page::Edit`] page, saved only by Save.
#[derive(Clone, Debug, Default, PartialEq)]
struct Draft {
    /// The saved combo it changes; None adds one.
    changes: Option<usize>,
    combo: HostCombo,
}

fn page_id() -> egui::Id {
    egui::Id::unique("settings-host-combos")
}

/// The open page, kept in egui's memory while the Settings screen shows.
pub fn open(ctx: &egui::Context) -> Option<Page> {
    ctx.data(|d| d.get_temp(page_id()))
}

pub fn set_open(ctx: &egui::Context, page: Option<Page>) {
    ctx.data_mut(|d| match page {
        Some(page) => {
            d.insert_temp(page_id(), page);
        }
        None => d.remove::<Page>(page_id()),
    });
    ctx.request_repaint();
}

/// Back from `page`: from a combo to the list, from the list to the Settings screen.
pub fn back(ctx: &egui::Context, page: Page) {
    set_open(ctx, (page == Page::Edit).then_some(Page::List));
}

fn draft(ctx: &egui::Context) -> Draft {
    ctx.data(|d| d.get_temp(page_id().with("draft")))
        .unwrap_or_default()
}

fn set_draft(ctx: &egui::Context, draft: Draft) {
    ctx.data_mut(|d| d.insert_temp(page_id().with("draft"), draft));
}

fn edit(ctx: &egui::Context, draft: Draft) {
    set_draft(ctx, draft);
    set_open(ctx, Some(Page::Edit));
}

/// How many there are, for the Settings screen's row.
pub fn count_text(combos: &[HostCombo]) -> String {
    match combos.len() {
        0 => "None".to_string(),
        n => n.to_string(),
    }
}

/// The list: a tap on one opens it, and Add a combo opens an empty one.
pub fn list(ui: &mut egui::Ui, combos: &[HostCombo]) {
    let ctx = ui.ctx().clone();
    ui.add_space(14.0);
    look::group(ui, |g| {
        for (i, combo) in combos.iter().enumerate() {
            let keys = combo.keys_text();
            let detail = (!combo.name.is_empty()).then_some((keys.as_str(), None));
            if g.tap_row(None, &combo.title(), detail, look::chevron).clicked() {
                let draft = Draft {
                    changes: Some(i),
                    combo: combo.clone(),
                };
                edit(&ctx, draft);
            }
        }
        if g.tap_row(Some(Icon::Plus), "Add a combo", None, look::chevron)
            .clicked()
        {
            edit(&ctx, Draft::default());
        }
    });
    look::note(ui, if PHONE { PHONE_NOTE } else { DESKTOP_NOTE });
}

/// The nav bar's Save on the [`Page::Edit`] page, grey until a key is chosen.
pub fn save_button(ui: &mut egui::Ui, combos: &mut Vec<HostCombo>) {
    let ctx = ui.ctx().clone();
    let Draft { changes, mut combo } = draft(&ctx);
    let ready = !combo.keys().is_empty();
    let save = ui
        .add_enabled_ui(ready, |ui| ios5::bar_button(ui, "Save"))
        .inner;
    if !save.clicked() {
        return;
    }
    combo.name = combo.name.trim().to_string();
    match changes.and_then(|i| combos.get_mut(i)) {
        Some(saved) => *saved = combo,
        None => combos.push(combo),
    }
    set_open(&ctx, Some(Page::List));
}

/// The page of one Host key combo: its name, what it sends, the modifiers and keys to choose from, and Delete for a
/// saved one.
pub fn edit_page(ui: &mut egui::Ui, combos: &mut Vec<HostCombo>, live: bool) {
    let ctx = ui.ctx().clone();
    let before = draft(&ctx);
    let mut now = before.clone();
    let combo = &mut now.combo;

    ui.add_space(14.0);
    look::group(ui, |g| {
        g.custom(|ui| {
            let name = ui.label(egui::RichText::new("Name").font(ios5::font(ui.ctx(), 17.0, true)));
            ui.add(
                egui::TextEdit::singleline(&mut combo.name)
                    .hint_text("Optional, e.g. Show desktop")
                    .char_limit(NAME_LENGTH)
                    .frame(egui::Frame::NONE)
                    .align(egui::Align2::LEFT_CENTER)
                    .min_size(vec2(0.0, look::TARGET))
                    .desired_width(f32::INFINITY),
            )
            .labelled_by(name.id);
        });
        let keys = combo.keys_text();
        g.setting("Sends", |ui| {
            ui.label(if keys.is_empty() {
                "Choose its keys below"
            } else {
                &keys
            });
        });
    });

    look::section(ui, "Held down");
    key_rows(ui, |ui| {
        for modifier in MODIFIERS {
            let held = combo.modifiers.contains(&modifier);
            if key_button(ui, modifier.name(), held) {
                flip(&mut combo.modifiers, modifier);
            }
        }
    });

    look::section(ui, "Key");
    for keys in key_groups() {
        key_rows(ui, |ui| {
            for key in keys {
                let chosen = combo.key == Some(key);
                if key_button(ui, key_label(key), chosen) {
                    combo.key = (!chosen).then_some(key);
                }
            }
        });
        ui.add_space(4.0);
    }

    if let Some(i) = now.changes {
        ui.add_space(14.0);
        if look::secondary(ui, "Delete", true).clicked() && live {
            if i < combos.len() {
                combos.remove(i);
            }
            set_open(&ctx, Some(Page::List));
        }
    }
    if live && now != before {
        set_draft(&ctx, now);
        // What it sends, and Save, are drawn before the keys.
        ctx.request_repaint();
    }
}

fn flip(modifiers: &mut std::collections::BTreeSet<Modifier>, modifier: Modifier) {
    if !modifiers.remove(&modifier) {
        modifiers.insert(modifier);
    }
}

/// Every key but the modifiers: letters and digits, F1 to F12, the named keys, then the signs.
fn key_groups() -> [Vec<Key>; 4] {
    let mut groups: [Vec<Key>; 4] = Default::default();
    for &key in Key::ALL {
        if key.modifier().is_some() {
            continue;
        }
        let label = key_label(key);
        let group = match label.chars().next() {
            Some(c) if label.len() == 1 => {
                if c.is_ascii_alphanumeric() {
                    0
                } else {
                    3
                }
            }
            Some('F') => 1,
            _ => 2,
        };
        groups[group].push(key);
    }
    groups
}

/// Keys side by side, on as many rows as they need.
fn key_rows(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        add(ui);
    });
}

/// A key like the Keyboard toolbar's, blue while it is chosen: true when tapped.
fn key_button(ui: &mut egui::Ui, label: &str, chosen: bool) -> bool {
    let font = ios5::font(ui.ctx(), 16.0, true);
    let text = ui
        .painter()
        .layout_no_wrap(label.to_string(), font, egui::Color32::PLACEHOLDER);
    let size = vec2((text.size().x + 20.0).max(look::TARGET), look::TARGET);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, chosen, label));
    let blue = chosen || response.is_pointer_button_down_on();
    let (colour, emboss) = ios5::paint_key(ui.painter(), rect.shrink2(vec2(2.0, 4.0)), blue);
    let at = Align2::CENTER_CENTER.align_size_within_rect(text.size(), rect);
    ios5::embossed(ui.painter(), at.center(), text, colour, emboss);
    response.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Settings;
    use crate::shell::ui::settings;
    use crate::shell::ui::shots::{PHONE as SIZE, assert_inside, input_with, lay_out, tap};

    /// The Settings screen on a phone, a second a frame, driven by what is written on it.
    struct Phone {
        ctx: egui::Context,
        settings: Settings,
        time: f64,
        saves: usize,
    }

    impl Phone {
        fn new(combos: Vec<HostCombo>) -> Phone {
            let mut phone = Phone {
                ctx: egui::Context::default(),
                settings: Settings {
                    host_combos: combos,
                    ..Settings::default()
                },
                time: 0.0,
                saves: 0,
            };
            // Tall, so that nothing has to be scrolled to.
            set_open(&phone.ctx, Some(Page::List));
            for _ in 0..3 {
                phone.frame(vec![]);
            }
            phone
        }

        fn frame(&mut self, events: Vec<egui::Event>) -> Vec<(String, egui::Rect)> {
            let raw = input_with(egui::vec2(393.0, 1600.0), None, self.time, events);
            self.time += 1.0;
            let mut out = self.ctx.run_ui(raw, |ui| {
                self.saves += usize::from(settings::show(ui, &mut self.settings).changed);
            });
            let texts = crate::shell::phone_shots::painted(&out);
            out.textures_delta.clear();
            texts
        }

        fn tap(&mut self, text: &str) {
            self.frame(vec![]);
            let texts = self.frame(vec![]);
            let (_, at) = texts
                .iter()
                .rfind(|(t, _)| t == text)
                .unwrap_or_else(|| panic!("no {text:?} on the screen: {texts:?}"));
            self.frame(tap(at.center()));
        }

        fn typed(&mut self, text: &str) {
            // The tap on the field gave it the keyboard.
            self.frame(vec![egui::Event::Text(text.to_string())]);
        }
    }

    fn combo(name: &str, modifiers: &[Modifier], key: Option<Key>) -> HostCombo {
        HostCombo {
            name: name.to_string(),
            modifiers: modifiers.iter().copied().collect(),
            key,
        }
    }

    #[test]
    fn one_is_added_and_named_by_taps() {
        let mut phone = Phone::new(vec![]);
        phone.tap("Add a combo");
        phone.tap("Optional, e.g. Show desktop");
        phone.typed("Show desktop");
        phone.tap("Super");
        phone.tap("E");
        // A second key takes the first one's place.
        phone.tap("D");
        assert!(phone.settings.host_combos.is_empty(), "not before Save");
        phone.tap("Save");
        let want = combo("Show desktop", &[Modifier::Super], Some(Key::D));
        assert_eq!(phone.settings.host_combos, [want]);
        assert_eq!(phone.saves, 1);
        assert_eq!(open(&phone.ctx), Some(Page::List));
    }

    #[test]
    fn nothing_is_saved_without_a_key() {
        let mut phone = Phone::new(vec![]);
        phone.tap("Add a combo");
        phone.tap("Save");
        assert_eq!(open(&phone.ctx), Some(Page::Edit));
        // Chosen and let go again.
        phone.tap("Alt");
        phone.tap("Alt");
        phone.tap("Save");
        assert!(phone.settings.host_combos.is_empty());
        // A modifier alone is a key to send.
        phone.tap("Super");
        phone.tap("Save");
        let want = combo("", &[Modifier::Super], None);
        assert_eq!(phone.settings.host_combos, [want]);
    }

    #[test]
    fn a_saved_one_is_changed_or_deleted() {
        let close = combo("", &[Modifier::Alt], Some(Key::F4));
        let tab = combo("Tab back", &[Modifier::Ctrl], Some(Key::T));
        let mut phone = Phone::new(vec![close.clone(), tab]);
        phone.tap("Tab back");
        phone.tap("Shift");
        phone.tap("Save");
        let changed = combo("Tab back", &[Modifier::Ctrl, Modifier::Shift], Some(Key::T));
        assert_eq!(phone.settings.host_combos, [close, changed.clone()]);
        phone.tap("Alt+F4");
        phone.tap("Delete");
        assert_eq!(phone.settings.host_combos, [changed]);
        assert_eq!(open(&phone.ctx), Some(Page::List));
    }

    #[test]
    fn back_drops_the_changes() {
        let close = combo("", &[Modifier::Alt], Some(Key::F4));
        let mut phone = Phone::new(vec![close.clone()]);
        phone.tap("Alt+F4");
        phone.tap("Shift");
        phone.tap("Back");
        assert_eq!(open(&phone.ctx), Some(Page::List));
        phone.tap("Settings");
        assert_eq!(open(&phone.ctx), None);
        assert_eq!(phone.settings.host_combos, [close]);
        assert_eq!(phone.saves, 0);
    }

    #[test]
    fn every_key_but_the_modifiers_can_be_chosen_once() {
        let mut keys = key_groups().concat();
        keys.sort();
        let mut want: Vec<Key> = Key::ALL.to_vec();
        want.retain(|k| k.modifier().is_none());
        want.sort();
        assert_eq!(keys, want);
    }

    #[test]
    fn the_font_has_every_letter_of_the_notes() {
        let phone = Phone::new(vec![]);
        let font = ios5::font(&phone.ctx, 15.0, false);
        assert_ne!(font.family, egui::FontFamily::Proportional, "the kit's");
        phone.ctx.fonts_mut(|f| {
            for note in [PHONE_NOTE, DESKTOP_NOTE] {
                assert!(f.has_glyphs(&font, note), "{note}");
            }
            // What the iPhone drew as an empty box.
            assert!(!f.has_glyphs(&font, "⋯"));
        });
    }

    #[test]
    fn the_pages_fit_an_upright_phone() {
        let named = combo("Show desktop", &[Modifier::Super], Some(Key::D));
        for page in [Page::List, Page::Edit] {
            let mut settings = Settings {
                host_combos: vec![named.clone(); 3],
                ..Settings::default()
            };
            let (rects, safe) = lay_out(SIZE, |ui| {
                set_open(ui.ctx(), Some(page));
                settings::show(ui, &mut settings);
            });
            // The keys are taller than the screen and scroll.
            let below_top =
                egui::Rect::from_min_max(safe.min, egui::pos2(safe.max.x, f32::INFINITY));
            assert_inside(&rects, below_top);
        }
    }
}

/// Pictures of the pages: `LUMEN_SHOT_DIR=<dir> cargo test -p lumen-app --lib host_combo_pictures -- --ignored`.
#[cfg(test)]
mod shot {
    use super::*;
    use crate::config::Settings;
    use crate::shell::ui::settings;
    use crate::shell::ui::shots::{PHONE_INSETS, draw_as, gpu, shot_dir};
    use crate::snapshot::{is_blank, write_png};

    #[test]
    #[ignore = "needs a GPU; a look check by eye"]
    fn host_combo_pictures() {
        let (gpu, dir) = (gpu(), shot_dir());
        let named = HostCombo {
            name: "Show desktop".to_string(),
            modifiers: [Modifier::Super].into(),
            key: Some(Key::D),
        };
        let unnamed = HostCombo {
            name: String::new(),
            modifiers: [Modifier::Ctrl, Modifier::Shift].into(),
            key: Some(Key::T),
        };
        let phone = vec2(390.0, 844.0);
        let pages = [
            ("list", phone, Page::List, Draft::default()),
            ("add", phone, Page::Edit, Draft::default()),
            (
                "edit",
                vec2(390.0, 1200.0),
                Page::Edit,
                Draft {
                    changes: Some(0),
                    combo: named.clone(),
                },
            ),
            (
                "edit-desktop",
                vec2(1280.0, 800.0),
                Page::Edit,
                Draft {
                    changes: Some(1),
                    combo: unnamed.clone(),
                },
            ),
        ];
        for (theme_name, theme) in [("light", egui::Theme::Light), ("dark", egui::Theme::Dark)] {
            for (name, size, page, draft) in &pages {
                let mut settings = Settings {
                    host_combos: vec![named.clone(), unnamed.clone()],
                    ..Settings::default()
                };
                let insets = (size.x < 600.0).then_some(PHONE_INSETS);
                let frames = vec![vec![]; 4];
                let picture = draw_as(&gpu, *size, insets, theme, 2.0, &frames, |ui| {
                    set_open(ui.ctx(), Some(*page));
                    set_draft(ui.ctx(), draft.clone());
                    settings::show(ui, &mut settings);
                });
                assert!(!is_blank(&picture), "{name} is blank");
                let path = dir.join(format!("host-combos-{name}-{theme_name}.png"));
                write_png(&picture, &path).unwrap();
                eprintln!("wrote {}", path.display());
            }
        }
    }
}
