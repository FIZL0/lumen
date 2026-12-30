//! The Settings screen: every setting on a screen of its own, in groups (Display, Quality, Input, Sound and
//! clipboard, Finding computers), opened from the gear on the Host list (docs/ux.md; concept K3, option B).
//! A Host's own Virtual display choice lives in that Host's details sheet, not here. In the desktop's look the same
//! settings are panes beside the source list ([`desktop`]).

use crate::config::{ChromaChoice, CodecChoice, Settings};
use crate::frame_rate::FrameRateChoice;
use crate::more_settings::{
    CommandChoice, GrabChoice, MouseChoice, PrefixChoice, ScalingChoice, TouchChoice,
};
use crate::portrait::PortraitChoice;
use crate::resolution::ResolutionChoice;
use crate::shell::phone_layout;

use super::{host_combos, look, transition};

pub mod desktop;

/// What the person did on the Settings screen this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SettingsOutcome {
    /// A setting changed: save them.
    pub changed: bool,
    /// Back to the Host list.
    pub back: bool,
}

const FIXED_SIZES: [(u32, u32); 4] = [(1280, 720), (1920, 1080), (2560, 1440), (3840, 2160)];
const CODECS: [CodecChoice; 4] = [
    CodecChoice::Auto,
    CodecChoice::H264,
    CodecChoice::Hevc,
    CodecChoice::Av1,
];
const CHROMAS: [ChromaChoice; 2] = [ChromaChoice::Auto, ChromaChoice::Yuv420];
/// The bitrate when Automatic bitrate is turned off, in kbps.
const FIRST_BITRATE: u32 = 20_000;
const CHROMA_NOTE: &str =
    "4:4:4 keeps coloured text sharp when the Host and this device can; 4:2:0 needs less bitrate.";
const GRAB_MOUSE: &str = "Mouse when grabbed";
const GRAB_MOUSE_NOTE: &str =
    "Absolute: the pointer can leave the window. Relative: it is locked in, and moves at the computer's own speed.";
const COMMAND_KEY: &str = "Command key sends";
/// Whether to show the Command key sends row. The tests lay it out and draw it on every platform.
const COMMAND_KEY_SHOWN: bool = CommandChoice::HERE || cfg!(test);
const CLIPBOARD_NOTE: &str =
    "Clipboard sync keeps copied text the same here and on an Apollo Host; Sunshine has no clipboard.";

/// What each Command key sends choice does here.
fn command_key_note() -> &'static str {
    if phone_layout() {
        "For a hardware keyboard. Ctrl: Command+C and Command+V copy and paste on the computer. Super: Command \
         shortcuts stay on this device."
    } else {
        "Ctrl: Command+C and Command+V copy and paste on a Linux or Windows computer. Without Input grab, Super stays \
         on this Mac, and so do Command+Q and Command+H."
    }
}

/// Every Resolution choice.
fn resolutions() -> Vec<ResolutionChoice> {
    let fixed = FIXED_SIZES.map(|(width, height)| ResolutionChoice::Fixed { width, height });
    std::iter::once(ResolutionChoice::FollowWindow).chain(fixed).collect()
}

/// Every Key combo prefix choice; None leaves it to the bindings file.
fn prefixes() -> Vec<Option<PrefixChoice>> {
    std::iter::once(None).chain(PrefixChoice::ALL.map(Some)).collect()
}

/// The words for a Resolution choice.
fn resolution_text(r: ResolutionChoice) -> String {
    match r {
        ResolutionChoice::FollowWindow if phone_layout() => "Fit this screen".to_string(),
        ResolutionChoice::FollowWindow => "Fit the window".to_string(),
        ResolutionChoice::Fixed { width, height } => format!("{width}x{height}"),
    }
}

fn codec_text(c: CodecChoice) -> &'static str {
    match c {
        CodecChoice::Auto => "Auto",
        CodecChoice::H264 => "H.264",
        CodecChoice::Hevc => "HEVC",
        CodecChoice::Av1 => "AV1",
    }
}

fn chroma_text(c: ChromaChoice) -> &'static str {
    match c {
        ChromaChoice::Auto => "4:4:4 when able",
        ChromaChoice::Yuv420 => "4:2:0 only",
    }
}

/// A setting whose choices are too many or too long for a segmented control: its row opens them as a list on a
/// screen of its own, the chosen one with a checkmark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ChoiceList {
    Resolution,
    FrameRate,
    Touch,
    KeyComboPrefix,
}

impl ChoiceList {
    /// The setting's name: its row's, and the title of its list.
    fn title(self) -> &'static str {
        match self {
            ChoiceList::Resolution => "Resolution",
            ChoiceList::FrameRate => "Frame rate",
            ChoiceList::Touch => "Touch",
            ChoiceList::KeyComboPrefix => "Key combo prefix",
        }
    }

    /// The chosen value, in the words its list has.
    fn value(self, s: &Settings) -> String {
        match self {
            ChoiceList::Resolution => resolution_text(s.resolution),
            ChoiceList::FrameRate => s.fps.label(),
            ChoiceList::Touch => s.touch.label().to_string(),
            ChoiceList::KeyComboPrefix => prefix_text(s.combo_prefix),
        }
    }

    /// Every choice as a row; a tap takes it.
    fn rows(self, g: &mut look::Group<'_>, s: &mut Settings) {
        match self {
            ChoiceList::Resolution => {
                check_rows(g, &mut s.resolution, &resolutions(), resolution_text);
            }
            ChoiceList::FrameRate => check_rows(
                g,
                &mut s.fps,
                FrameRateChoice::SHOWN,
                FrameRateChoice::label,
            ),
            ChoiceList::Touch => check_rows(g, &mut s.touch, &TouchChoice::ALL, |c| {
                c.label().to_string()
            }),
            ChoiceList::KeyComboPrefix => {
                check_rows(g, &mut s.combo_prefix, &prefixes(), prefix_text);
            }
        }
    }
}

fn prefix_text(p: Option<PrefixChoice>) -> String {
    p.map_or_else(|| "As in input.toml".to_string(), PrefixChoice::label)
}

/// Where the open list is kept while the Settings screen shows: in egui's memory.
fn open_list_id() -> egui::Id {
    egui::Id::unique("settings-open-list")
}

fn open_list(ctx: &egui::Context) -> Option<ChoiceList> {
    ctx.data(|d| d.get_temp(open_list_id()))
}

fn set_open_list(ctx: &egui::Context, list: Option<ChoiceList>) {
    ctx.data_mut(|d| match list {
        Some(list) => {
            d.insert_temp(open_list_id(), list);
        }
        None => d.remove::<ChoiceList>(open_list_id()),
    });
    ctx.request_repaint();
}

/// A row for each of `choices`, a checkmark on the one that is `value`.
fn check_rows<T: Copy + PartialEq>(
    g: &mut look::Group<'_>,
    value: &mut T,
    choices: &[T],
    text: impl Fn(T) -> String,
) {
    for &choice in choices {
        let chosen = *value == choice;
        let text = text(choice);
        let row = g.tap_row(None, &text, None, |ui| {
            if chosen {
                look::checkmark(ui);
            }
        });
        row.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::RadioButton, true, chosen, &text)
        });
        if row.clicked() {
            *value = choice;
        }
    }
}

/// The row of a setting with a list: its value and a chevron. A tap opens the list.
fn list_row(g: &mut look::Group<'_>, list: ChoiceList, s: &Settings) {
    if value_row(g, list.title(), &list.value(s)) {
        set_open_list(&g.ui.ctx().clone(), Some(list));
    }
}

/// A row that opens a page: its value and a chevron on its right. True when tapped.
fn value_row(g: &mut look::Group<'_>, title: &str, value: &str) -> bool {
    let row = g.tap_row(None, title, None, |ui| {
        look::chevron(ui);
        let mut text = egui::RichText::new(value);
        // On a pressed row the kit makes all text white.
        if ui.visuals().override_text_color.is_none() {
            text = text.color(look::ios5::palette(ui).detail);
        }
        ui.label(text);
    });
    row.widget_info(|| {
        let label = format!("{title}, {value}");
        egui::WidgetInfo::labeled(egui::Role::Button, true, label)
    });
    row.clicked()
}

/// The row of a setting with a few short choices: a segmented control on its right.
fn segments_row<T: Copy + PartialEq>(
    g: &mut look::Group<'_>,
    name: &str,
    value: &mut T,
    choices: &[(T, &str)],
) {
    /// The controls' width, the same on every row so they line up.
    const WIDTH: f32 = 252.0;
    g.setting(name, |ui| {
        let size = egui::vec2(WIDTH.min(ui.available_width()), look::TARGET);
        ui.allocate_ui(size, |ui| look::ios5::segmented(ui, value, choices));
    });
}

/// The bitrate's slider: a round knob, and the value at its right, which can be typed too.
fn bitrate_slider(ui: &mut egui::Ui, kbps: &mut u32) {
    const RANGE: std::ops::RangeInclusive<u32> = 2_000..=150_000;
    /// Room for the longest value, "150000 kbps".
    const VALUE: f32 = 112.0;
    let p = look::ios5::palette(ui);
    ui.spacing_mut().slider_width = (ui.available_width() - VALUE - 8.0).max(80.0);
    ui.scope(|ui| {
        let w = &mut ui.visuals_mut().widgets;
        for state in [&mut w.inactive, &mut w.hovered, &mut w.active] {
            state.bg_fill = p.knob;
            state.fg_stroke.color = p.chevron;
        }
        ui.add(
            egui::Slider::new(kbps, RANGE)
                .logarithmic(true)
                .show_value(false)
                .handle_shape(egui::style::HandleShape::Circle),
        );
    });
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        look::value_style(ui);
        ui.spacing_mut().button_padding.x = 0.0;
        ui.add(
            egui::DragValue::new(kbps)
                .range(RANGE)
                .suffix(" kbps")
                .speed(100.0),
        );
    });
}

/// Draws the Settings screen, or over it the list of one setting's choices or the Host key combos. Its own scroll area: on a phone the
/// groups are taller than the screen.
pub fn show(ui: &mut egui::Ui, s: &mut Settings) -> SettingsOutcome {
    let before = s.clone();
    let list = open_list(ui.ctx());
    let combos = host_combos::open(ui.ctx());
    let mut back = look::back_pressed(ui.ctx());
    let id = egui::Id::unique("settings-pages");
    let depth = |(list, combos): &(Option<ChoiceList>, Option<host_combos::Page>)| match combos {
        Some(host_combos::Page::Edit) => 2,
        Some(host_combos::Page::List) => 1,
        None => u8::from(list.is_some()),
    };
    back |= transition::pages(ui, id, (list, combos), depth, |ui, (list, combos), live| {
        look::apply(ui);
        let mut unchanged = before.clone();
        // The page sliding away changes nothing.
        let s = if live { &mut *s } else { &mut unchanged };
        let s = std::cell::RefCell::new(s);
        let none = |_: &mut egui::Ui| {};
        match (combos, list) {
            (Some(combos), _) => {
                let to = match combos {
                    host_combos::Page::List => "Settings",
                    host_combos::Page::Edit => "Back",
                };
                let save = |ui: &mut egui::Ui| {
                    if *combos == host_combos::Page::Edit {
                        host_combos::save_button(ui, &mut s.borrow_mut().host_combos);
                    }
                };
                page(ui, combos.title(), Some(to), save, |ui| {
                    let all = &mut s.borrow_mut().host_combos;
                    match combos {
                        host_combos::Page::List => host_combos::list(ui, all),
                        host_combos::Page::Edit => host_combos::edit_page(ui, all, live),
                    }
                })
            }
            (None, None) => page(ui, "Settings", None, none, |ui| {
                groups(ui, &mut s.borrow_mut());
            }),
            (None, Some(list)) => page(ui, list.title(), Some("Settings"), none, |ui| {
                ui.add_space(14.0);
                look::group(ui, |g| list.rows(g, &mut s.borrow_mut()));
            }),
        }
    });
    if back && let Some(page) = combos {
        host_combos::back(ui.ctx(), page);
    } else if back && list.is_some() {
        set_open_list(ui.ctx(), None);
    }
    SettingsOutcome {
        changed: *s != before,
        // Back from a list goes to the Settings screen.
        back: back && list.is_none() && combos.is_none(),
    }
}

/// The Settings screen itself (`over` is None) or a page over it, whose back button says `over`, with `right` at the
/// right end of its bar: `body` scrolls under the bar. True when the back button was tapped.
fn page(
    ui: &mut egui::Ui,
    title: &str,
    over: Option<&str>,
    right: impl FnOnce(&mut egui::Ui),
    body: impl FnOnce(&mut egui::Ui),
) -> bool {
    let narrow = ui.available_width() < look::NARROW_WIDTH;
    let margin = if narrow { 12 } else { 24 };
    let bar = egui::Margin {
        left: margin,
        right: margin,
        // `back_bar` covers 4 points above it, `nav_bar` none.
        top: if over.is_some() { 0 } else { 4 },
        bottom: 4,
    };
    let tapped = egui::Frame::new()
        .inner_margin(bar)
        .show(ui, |ui| {
            look::column(ui, |ui| {
                if let Some(over) = over {
                    let back = |ui: &mut egui::Ui| look::ios5::back_button(ui, over);
                    look::nav_bar(ui, title, back, right).0.clicked()
                } else {
                    look::back_bar(ui, title)
                }
            })
        })
        .inner;
    // One place scrolled to for each page: back from a list, Settings is where it was.
    egui::ScrollArea::vertical().id_salt(title).show(ui, |ui| {
        egui::Frame::new()
            .inner_margin(egui::Margin {
                left: margin,
                right: margin,
                top: 0,
                bottom: 24,
            })
            .show(ui, |ui| look::column(ui, body));
    });
    tapped
}

/// The groups of settings.
fn groups(ui: &mut egui::Ui, s: &mut Settings) {
    look::section(ui, "Display");
    look::group(ui, |g| {
        list_row(g, ChoiceList::Resolution, s);
        let all = PortraitChoice::ALL.map(|c| (c, c.label()));
        segments_row(g, "Portrait", &mut s.portrait, &all);
        list_row(g, ChoiceList::FrameRate, s);
        let all = ScalingChoice::ALL.map(|c| (c, c.label()));
        segments_row(g, "Scaling", &mut s.scaling, &all);
        g.toggle("Virtual display", &mut s.virtual_display);
    });
    look::note(
        ui,
        "Virtual display asks Apollo for a display sized to the Stream. Each computer can keep its own choice, \
         in its details on the list.",
    );

    look::section(ui, "Quality");
    look::group(ui, |g| {
        segments_row(g, "Codec", &mut s.codec, &CODECS.map(|c| (c, codec_text(c))));
        segments_row(
            g,
            "Colour",
            &mut s.chroma,
            &CHROMAS.map(|c| (c, chroma_text(c))),
        );
        let mut auto = s.bitrate_kbps == 0;
        if g.toggle("Automatic bitrate", &mut auto) {
            s.bitrate_kbps = if auto { 0 } else { FIRST_BITRATE };
        }
        if !auto {
            g.custom(|ui| bitrate_slider(ui, &mut s.bitrate_kbps));
        }
    });
    look::note(ui, CHROMA_NOTE);

    look::section(ui, "Input");
    look::group(ui, |g| {
        list_row(g, ChoiceList::Touch, s);
        // Phones have no Input grab: the keyboard and touch already go to the Stream.
        if !phone_layout() {
            let all = GrabChoice::ALL.map(|c| (c, c.label()));
            segments_row(g, "Input grab", &mut s.input_grab, &all);
            let all = MouseChoice::ALL.map(|c| (c, c.label()));
            segments_row(g, GRAB_MOUSE, &mut s.grab_mouse, &all);
        }
        if COMMAND_KEY_SHOWN {
            let all = CommandChoice::ALL.map(|c| (c, c.label()));
            segments_row(g, COMMAND_KEY, &mut s.command_key, &all);
        }
        list_row(g, ChoiceList::KeyComboPrefix, s);
        let combos = host_combos::Page::List;
        if value_row(g, combos.title(), &host_combos::count_text(&s.host_combos)) {
            host_combos::set_open(g.ui.ctx(), Some(combos));
        }
    });

    if COMMAND_KEY_SHOWN {
        look::note(ui, command_key_note());
    }

    look::section(ui, "Sound and clipboard");
    look::group(ui, |g| {
        g.toggle("Play sound", &mut s.audio);
        g.toggle("Clipboard sync", &mut s.clipboard_sync);
    });
    look::note(ui, CLIPBOARD_NOTE);

    look::section(ui, "Finding computers");
    look::group(ui, |g| {
        g.toggle("Local network", &mut s.discover_lan);
        g.toggle("Tailscale", &mut s.discover_tailscale);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::ui::shots::{PHONE as PHONE_SIZE, assert_inside, lay_out, tap};

    #[test]
    fn settings_screen_fits_a_portrait_phone() {
        let mut settings = Settings {
            bitrate_kbps: 20_000,
            ..Settings::default()
        };
        let (rects, safe) = lay_out(PHONE_SIZE, |ui| {
            show(ui, &mut settings);
        });
        // The groups are taller than a phone screen and scroll: everything is inside the safe area's width
        // and below its top.
        let below_top = egui::Rect::from_min_max(safe.min, egui::pos2(safe.max.x, f32::INFINITY));
        assert_inside(&rects, below_top);
    }

    #[test]
    fn every_row_is_a_touch_target() {
        let mut settings = Settings::default();
        let (rects, _) = lay_out(PHONE_SIZE, |ui| {
            show(ui, &mut settings);
        });
        // The switches are 44 points high.
        let switches = rects
            .iter()
            .filter(|r| (r.width() - 77.0).abs() < 0.5)
            .count();
        assert!(switches >= 4, "{switches} switches");
        assert!(
            rects
                .iter()
                .filter(|r| (r.width() - 77.0).abs() < 0.5)
                .all(|r| r.height() >= look::TARGET - 0.5)
        );
    }

    /// The Settings screen on a phone, a second a frame.
    struct Phone {
        ctx: egui::Context,
        settings: Settings,
        time: f64,
    }

    impl Phone {
        fn new() -> Phone {
            let mut phone = Phone {
                ctx: egui::Context::default(),
                settings: Settings::default(),
                time: 0.0,
            };
            for _ in 0..3 {
                phone.frame(vec![]);
            }
            phone
        }

        fn frame(&mut self, events: Vec<egui::Event>) -> SettingsOutcome {
            let raw = egui::RawInput {
                time: Some(self.time),
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, PHONE_SIZE)),
                events,
                ..Default::default()
            };
            self.time += 1.0;
            let mut out = SettingsOutcome::default();
            self.ctx
                .run_ui(raw, |ui| out = show(ui, &mut self.settings))
                .drop_without_applying_deltas();
            out
        }

        fn escape(&mut self) -> SettingsOutcome {
            self.frame(vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }])
        }

        /// Taps down the middle of the screen from `y` on until a tap does what `done` looks for.
        fn tap_down(&mut self, y: f32, done: impl Fn(&Phone, SettingsOutcome) -> bool) {
            for step in 0..60 {
                let out = self.frame(tap(egui::pos2(60.0, y + step as f32 * 10.0)));
                if done(self, out) {
                    return;
                }
            }
            panic!("no tap did it");
        }
    }

    #[test]
    fn escape_goes_back() {
        assert!(Phone::new().escape().back);
    }

    #[test]
    fn a_long_choice_is_a_list_of_its_own() {
        let mut phone = Phone::new();
        // Resolution is the first row.
        phone.tap_down(50.0, |p, _| open_list(&p.ctx).is_some());
        assert_eq!(open_list(&phone.ctx), Some(ChoiceList::Resolution));
        assert_eq!(phone.settings, Settings::default());
        // A tap on a choice takes it, and the list stays.
        phone.frame(vec![]);
        phone.tap_down(110.0, |_, out| out.changed);
        let first = FIXED_SIZES[0];
        assert_eq!(
            phone.settings.resolution,
            ResolutionChoice::Fixed {
                width: first.0,
                height: first.1
            }
        );
        assert_eq!(open_list(&phone.ctx), Some(ChoiceList::Resolution));
        // Escape goes back to the Settings screen first, then out of it.
        assert!(!phone.escape().back);
        assert_eq!(open_list(&phone.ctx), None);
        assert!(phone.escape().back);
    }

    #[test]
    fn the_back_button_leaves_a_list_for_the_settings() {
        let mut phone = Phone::new();
        set_open_list(&phone.ctx, Some(ChoiceList::KeyComboPrefix));
        phone.frame(vec![]);
        assert!(!phone.frame(tap(egui::pos2(30.0, 22.0))).back);
        assert_eq!(open_list(&phone.ctx), None);
        phone.frame(vec![]);
        assert!(phone.frame(tap(egui::pos2(30.0, 22.0))).back);
    }

    #[test]
    fn every_list_fits_a_portrait_phone() {
        let mut settings = Settings::default();
        for list in [
            ChoiceList::Resolution,
            ChoiceList::FrameRate,
            ChoiceList::Touch,
            ChoiceList::KeyComboPrefix,
        ] {
            let (rects, safe) = lay_out(PHONE_SIZE, |ui| {
                set_open_list(ui.ctx(), Some(list));
                assert!(!show(ui, &mut settings).back);
            });
            assert_inside(&rects, safe);
        }
    }
}

/// Pictures of the Settings screen and its lists, light and dark, for a look check by eye:
/// `LUMEN_SHOT_DIR=<dir> cargo test -p lumen-app --lib settings_pictures -- --ignored`.
#[cfg(test)]
mod shot {
    use super::*;
    use crate::shell::ui::shots::{PHONE_INSETS, draw_as, gpu, shot_dir};
    use crate::snapshot::{is_blank, write_png};

    #[test]
    #[ignore = "needs a GPU; a look check by eye"]
    fn settings_pictures() {
        let (gpu, dir) = (gpu(), shot_dir());
        let phone = egui::vec2(390.0, 844.0);
        let pages = [
            ("phone", phone, None),
            ("phone-whole", egui::vec2(390.0, 1420.0), None),
            ("phone-resolution", phone, Some(ChoiceList::Resolution)),
            ("phone-touch", phone, Some(ChoiceList::Touch)),
        ];
        for (theme_name, theme) in [("light", egui::Theme::Light), ("dark", egui::Theme::Dark)] {
            for (name, size, list) in pages {
                let mut settings = Settings {
                    bitrate_kbps: 20_000,
                    ..Settings::default()
                };
                let insets = (size.x < 600.0).then_some(PHONE_INSETS);
                let frames = vec![vec![]; 4];
                let picture = draw_as(&gpu, size, insets, theme, 2.0, &frames, |ui| {
                    set_open_list(ui.ctx(), list);
                    show(ui, &mut settings);
                });
                assert!(!is_blank(&picture), "{name} is blank");
                let path = dir.join(format!("settings-{name}-{theme_name}.png"));
                write_png(&picture, &path).unwrap();
                eprintln!("wrote {}", path.display());
            }
        }
    }
}
