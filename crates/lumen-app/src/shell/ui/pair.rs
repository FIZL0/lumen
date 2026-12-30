//! The pairing sheet: a nav bar with Cancel, the PIN lumen chose, four big digits in boxes, with where to type them
//! on the Host and the Host's web page address to copy. When nobody sits at the Host, Apollo's one-time PIN can be typed here
//! instead (docs/ux.md, "Pairing"; concept K3, option B). It slides over the Host list.

use super::look;

mod desktop;

/// What the person did on the pairing sheet.
#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Cancel,
    /// Pair with Apollo's one-time PIN and the passphrase set with it, instead of the PIN shown.
    UseOneTimePin {
        pin: String,
        passphrase: String,
    },
}

/// The PIN of the pairing the sheet shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pin<'a> {
    /// lumen is still making it. The Host takes a PIN only once lumen has asked it to pair, and the first time
    /// lumen makes its client certificate before it asks. Holds the PIN to come, which is not shown.
    Making(&'a str),
    /// Type this one on the Host.
    Ready(&'a str),
    /// None: pairing with Apollo's one-time PIN.
    OneTime,
}

/// The address of a Host's web page, as typed on the Host itself, for the Host at `address` (`host[:port]`,
/// the port being its HTTP port). Sunshine and Apollo put the web page one port above the HTTP port
/// (47989 → 47990); an address that cannot be read gets the default.
pub fn web_page(address: &str) -> String {
    let http = lumen_proto::discover::parse_address(address)
        .map(|(_, port)| port)
        .unwrap_or(lumen_proto::discover::DEFAULT_HTTP_PORT);
    format!("https://localhost:{}", u32::from(http) + 1)
}

/// The one-time PIN form, kept in egui's memory while the sheet shows. Never logged.
#[derive(Clone, Default)]
struct OneTimePinForm {
    open: bool,
    pin: String,
    passphrase: String,
    error: Option<&'static str>,
}

/// Why a one-time PIN and passphrase cannot be sent, in words for the person.
fn check_one_time_pin(pin: &str, passphrase: &str) -> Result<(), &'static str> {
    if pin.len() != 4 || !pin.bytes().all(|b| b.is_ascii_digit()) {
        return Err("The one-time PIN is 4 digits.");
    }
    if passphrase.chars().count() < lumen_proto::pair_otp::MIN_PASSPHRASE_LEN {
        return Err("The passphrase is at least 4 characters.");
    }
    Ok(())
}

/// Draws the sheet over `ui` (the safe area). `address` is the Host's (`host[:port]`), for its web page address. A
/// tap beside the sheet does nothing: only Cancel (or Escape) gives a pairing up.
pub fn show(ui: &mut egui::Ui, host: &str, address: &str, pin: Pin<'_>) -> Action {
    let safe = ui.max_rect();
    let mut action = Action::None;
    if look::back_pressed(ui.ctx()) {
        action = Action::Cancel;
    }
    let id = egui::Id::unique("pair-sheet");
    let mac = look::mac2012::fits(ui.ctx());
    let (inner, _outside) = look::sheet(ui, id, safe, |ui| {
        if mac {
            return desktop::sheet(ui, host, address, pin);
        }
        let cancelled = look::sheet_bar(ui, &format!("Pair with {host}"));
        ui.add_space(12.0);
        let asked = match pin {
            Pin::OneTime => {
                ui.add_space(12.0);
                waiting(ui, "Pairing with the one-time PIN…");
                ui.add_space(12.0);
                None
            }
            Pin::Making(digits) | Pin::Ready(digits) => pin_or_form(ui, host, address, pin, digits),
        };
        if cancelled {
            Some(Action::Cancel)
        } else {
            asked
        }
    });
    inner.unwrap_or(action)
}

/// The PIN and its steps, or the one-time PIN form in their place: the sheet must stay short enough for the soft
/// keyboard.
fn pin_or_form(
    ui: &mut egui::Ui,
    host: &str,
    address: &str,
    pin: Pin<'_>,
    digits: &str,
) -> Option<Action> {
    let id = form_id(digits);
    let mut form: OneTimePinForm = ui.data_mut(|d| d.get_temp(id)).unwrap_or_default();
    let mut action = None;
    if form.open {
        action = one_time_pin_form(ui, &mut form);
    } else {
        // The boxes and the line keep their places when the PIN comes.
        let line = boxes(ui, pin, digits);
        ui.add_space(8.0);
        waiting(ui, line);
        ui.add_space(8.0);
        steps(ui, host, address);
        ui.add_space(14.0);
        if look::secondary(ui, "Nobody there? Use Apollo's one-time PIN", false).clicked() {
            form.open = true;
        }
    }
    ui.data_mut(|d| d.insert_temp(id, form));
    action
}

/// The PIN's boxes, empty while lumen makes it; what lumen waits for goes under them.
fn boxes(ui: &mut egui::Ui, pin: Pin<'_>, digits: &str) -> &'static str {
    if matches!(pin, Pin::Ready(_)) {
        pin_boxes(ui, digits);
        "Waiting for the computer…"
    } else {
        pin_skeleton(ui);
        "Making a PIN…"
    }
}

/// The small spinner and what lumen waits for, in the middle of the sheet.
fn waiting(ui: &mut egui::Ui, text: &str) {
    /// The spinner and the space after it.
    const SPINNER: f32 = 28.0;
    let colour = ui.visuals().weak_text_color();
    let line = egui::WidgetText::from(egui::RichText::new(text).color(colour)).into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        egui::TextStyle::Body,
    );
    let height = line.size().y.max(20.0);
    ui.allocate_ui(egui::vec2(ui.available_width(), height), |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().interact_size.y = height;
            ui.add_space(((ui.available_width() - SPINNER - line.size().x) / 2.0).max(0.0));
            look::spinner(ui);
            ui.label(line);
        });
    });
}

/// The boxes of the PIN's digits.
const DIGITS: usize = 4;

/// Four empty digit boxes across the middle of `ui`, named `label` for screen readers.
fn digit_boxes(ui: &mut egui::Ui, label: &str) -> [egui::Rect; DIGITS] {
    const BOX: egui::Vec2 = egui::vec2(60.0, 72.0);
    const STEP: f32 = 70.0;
    let size = egui::vec2(ui.available_width(), BOX.y);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, label));
    let cells = std::array::from_fn(|i| {
        let x = (i as f32 - (DIGITS - 1) as f32 / 2.0) * STEP;
        egui::Rect::from_center_size(rect.center() + egui::vec2(x, 0.0), BOX)
    });
    for cell in cells {
        look::ios5::paint_digit_box(ui, cell);
    }
    cells
}

/// The four digits, each in a box of its own. On dark the digits are the tallest bright thing on the screen
/// (scripts/iphone-check.sh reads them off a screenshot).
fn pin_boxes(ui: &mut egui::Ui, pin: &str) {
    let spoken: Vec<String> = pin.chars().map(String::from).collect();
    let cells = digit_boxes(ui, &format!("PIN {}", spoken.join(" ")));
    for (cell, digit) in cells.into_iter().zip(pin.chars()) {
        ui.painter().text(
            cell.center(),
            egui::Align2::CENTER_CENTER,
            digit,
            look::ios5::font(ui.ctx(), 48.0, true),
            ui.visuals().strong_text_color(),
        );
    }
}

/// The boxes before the PIN is made: a grey bar in each where its digit will be.
fn pin_skeleton(ui: &mut egui::Ui) {
    let cells = digit_boxes(ui, "Making a PIN");
    let bars = cells.map(|c| {
        let bar = egui::Rect::from_center_size(c.center(), egui::vec2(26.0, 34.0));
        (bar, 4.0)
    });
    let across = cells[0].union(cells[DIGITS - 1]);
    look::ios5::paint_placeholders(ui, across, &bars);
}

/// Where to type the PIN: the Host's web page, with its address to copy, then its PIN page.
fn steps(ui: &mut egui::Ui, host: &str, address: &str) {
    let page = web_page(address);
    look::group(ui, |g| {
        let first = format!("1. On {host}, open its web page (Sunshine or Apollo):");
        g.custom(|ui| {
            // Two lines on a phone: keep them off the row's edges.
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(0, 7))
                .show(ui, |ui| ui.add(egui::Label::new(first).wrap()));
        });
        let copy = g.tap_row(None, &page, None, |ui| look::pill(ui, "Copy", false));
        copy.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Copy {page}"))
        });
        if copy.clicked() {
            g.ui.ctx().copy_text(page.clone());
        }
        g.custom(|ui| ui.add(egui::Label::new("2. Go to PIN and type the four digits.").wrap()));
    });
}

/// Where the one-time PIN form is kept: one per pairing (its PIN is new each time), so a new pairing starts
/// with the form closed and empty.
fn form_id(pin: &str) -> egui::Id {
    egui::Id::unique(("one-time-pin-form", pin))
}

/// Opens the one-time PIN form of the pairing with this `pin` before it shows (Add a computer's "Pair with
/// Apollo's one-time PIN").
pub fn open_one_time_pin_form(ctx: &egui::Context, pin: &str) {
    ctx.data_mut(|d| {
        d.get_temp_mut_or_insert_with(form_id(pin), OneTimePinForm::default)
            .open = true;
    });
}

const ONE_TIME_PIN_HELP: &str = "On Apollo's web page, open PIN, then OTP Pairing: type a passphrase and press \
     Generate PIN. Type both here within 3 minutes.";

/// The form for Apollo's one-time PIN, opened by "Use Apollo's one-time PIN".
fn one_time_pin_form(ui: &mut egui::Ui, form: &mut OneTimePinForm) -> Option<Action> {
    /// A field in a table's row: the row is its box.
    fn field(text: &mut String) -> egui::TextEdit<'_> {
        egui::TextEdit::singleline(text)
            .frame(egui::Frame::NONE)
            .align(egui::Align2::LEFT_CENTER)
            .min_size(egui::vec2(0.0, look::TARGET))
            .desired_width(f32::INFINITY)
    }
    let bold = look::ios5::font(ui.ctx(), 17.0, true);
    ui.label(egui::RichText::new("Apollo's one-time PIN").font(bold));
    ui.add(
        egui::Label::new(
            egui::RichText::new(ONE_TIME_PIN_HELP).color(ui.visuals().weak_text_color()),
        )
        .wrap(),
    );
    ui.add_space(8.0);
    look::group(ui, |g| {
        // The two fields start at the same place, past the longer name.
        let mut row = |name: &str, edit: egui::TextEdit<'_>| {
            g.custom(|ui| {
                let bold = look::ios5::font(ui.ctx(), 17.0, true);
                let name = egui::RichText::new(name).font(bold);
                let start = ui.cursor().left();
                ui.label(name);
                ui.add_space((start + 122.0 - ui.cursor().left()).max(0.0));
                ui.add(edit);
            });
        };
        row(
            "One-time PIN",
            field(&mut form.pin).char_limit(4).hint_text("4 digits"),
        );
        row(
            "Passphrase",
            field(&mut form.passphrase)
                .password(true)
                .hint_text("4 characters or more"),
        );
    });
    if let Some(error) = form.error {
        ui.colored_label(ui.visuals().error_fg_color, error);
    }
    ui.add_space(8.0);
    if look::primary(ui, "Pair with the one-time PIN", true).clicked() {
        send(form)
    } else {
        None
    }
}

/// Sends what the form holds and empties it, or has it say what is wrong.
fn send(form: &mut OneTimePinForm) -> Option<Action> {
    if let Err(e) = check_one_time_pin(form.pin.trim(), &form.passphrase) {
        form.error = Some(e);
        return None;
    }
    let sent = std::mem::take(form);
    Some(Action::UseOneTimePin {
        pin: sent.pin.trim().to_string(),
        passphrase: sent.passphrase,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::ui::shots::{PHONE, assert_inside, lay_out, tap};

    #[test]
    fn one_time_pin_is_four_digits_and_passphrase_four_characters() {
        assert!(check_one_time_pin("4821", "abcd").is_ok());
        assert!(check_one_time_pin("482", "abcd").is_err());
        assert!(check_one_time_pin("48a1", "abcd").is_err());
        assert!(check_one_time_pin("48210", "abcd").is_err());
        assert!(check_one_time_pin("4821", "abc").is_err());
    }

    #[test]
    fn web_page_port_is_the_hosts_http_port_plus_one() {
        // The Test host: HTTP port 57989, web page on 57990.
        assert_eq!(web_page("10.0.0.2:57989"), "https://localhost:57990");
        assert_eq!(web_page("[fd00::1]:57989"), "https://localhost:57990");
        // A default Host, with or without its port written.
        assert_eq!(web_page("10.0.0.2:47989"), "https://localhost:47990");
        assert_eq!(web_page("desk"), "https://localhost:47990");
        // An address that cannot be read falls back to the default.
        assert_eq!(web_page("host:"), "https://localhost:47990");
    }

    #[test]
    fn the_form_opens_for_its_own_pairing_only() {
        let ctx = egui::Context::default();
        open_one_time_pin_form(&ctx, "4821");
        let open = |pin| {
            ctx.data(|d| d.get_temp::<OneTimePinForm>(form_id(pin)))
                .is_some_and(|f| f.open)
        };
        assert!(open("4821"));
        // A new pairing has a new PIN, and starts with the form closed.
        assert!(!open("1234"));
    }

    const LONG: &str = "a-desktop-with-a-very-long-hostname-indeed";

    #[test]
    fn pairing_sheet_fits_a_portrait_phone() {
        for (pin, form_open) in [
            (Pin::Making("4821"), false),
            (Pin::Ready("4821"), false),
            (Pin::Ready("4821"), true),
            (Pin::OneTime, false),
        ] {
            let (rects, safe) = lay_out(PHONE, |ui| {
                if form_open {
                    open_one_time_pin_form(ui.ctx(), "4821");
                }
                let address = format!("{LONG}:57989");
                assert_eq!(show(ui, LONG, &address, pin), Action::None);
            });
            assert_inside(&rects, safe);
        }
    }

    /// Runs the sheet on a phone with one last frame of `events`: what it did, and all the text drawn.
    fn last_frame(pin: Pin<'_>, events: Vec<egui::Event>) -> (Action, egui::Rect, String) {
        crate::shell::PHONE_LAYOUT_IN_TEST.set(true);
        let ctx = egui::Context::default();
        let mut got = Action::None;
        let mut shapes = Vec::new();
        for (i, events) in [vec![], vec![], vec![], events].into_iter().enumerate() {
            let raw = egui::RawInput {
                time: Some(i as f64),
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, PHONE)),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(raw, |ui| got = show(ui, "desk", "desk:47989", pin));
            shapes = std::mem::take(&mut out.shapes);
            out.drop_without_applying_deltas();
        }
        let sheet = ctx
            .memory(|m| m.area_rect(egui::Id::unique("pair-sheet")))
            .expect("the sheet is up");
        let text = shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some(t.galley.text().to_string()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("|");
        (got, sheet, text)
    }

    #[test]
    fn the_pin_shows_only_once_it_can_be_typed() {
        let (_, making, text) = last_frame(Pin::Making("4821"), vec![]);
        assert!(text.contains("Making a PIN…"), "{text}");
        assert!(!text.contains("4|8|2|1"), "{text}");
        let (_, ready, text) = last_frame(Pin::Ready("4821"), vec![]);
        assert!(text.contains("4|8|2|1"), "{text}");
        assert!(text.contains("Waiting for the computer…"), "{text}");
        // Nothing jumps when the PIN comes.
        assert_eq!(making, ready);
    }

    #[test]
    fn cancel_in_the_bar_gives_the_pairing_up_in_every_state() {
        for pin in [Pin::Making("4821"), Pin::Ready("4821"), Pin::OneTime] {
            let (_, sheet, _) = last_frame(pin, vec![]);
            let cancel = sheet.min + egui::vec2(30.0, 22.0);
            assert_eq!(last_frame(pin, tap(cancel)).0, Action::Cancel);
            // The dimmed screen beside the sheet does nothing.
            let beside = egui::pos2(200.0, sheet.top() - 20.0);
            assert_eq!(last_frame(pin, tap(beside)).0, Action::None);
        }
    }
}

/// Pictures of the pairing sheet, light and dark, drawn offscreen with egui-wgpu, for a look check by eye:
/// `LUMEN_SHOT_DIR=<dir> cargo test -p lumen-app --lib pair_screen_pictures -- --ignored`.
/// Ignored in the gate: it needs a GPU.
#[cfg(test)]
mod shot {
    use super::{Action, Pin, open_one_time_pin_form, show};
    use crate::config::Settings;
    use crate::shell::ui::hosts::HostsScreen;
    use crate::shell::ui::shots::{PHONE_INSETS, draw_as, gpu, shot_dir};
    use crate::snapshot::{is_blank, write_png};

    #[test]
    #[ignore = "needs a GPU; a look check by eye"]
    fn pair_screen_pictures() {
        let (gpu, dir) = (gpu(), shot_dir());
        let shots = [
            ("making-pin", Pin::Making("4821"), false),
            ("pin", Pin::Ready("4821"), false),
            ("one-time-pin-form", Pin::Ready("4821"), true),
            ("one-time-pin-pairing", Pin::OneTime, false),
        ];
        // The phone at three pixels a point, as scripts/iphone-check.sh reads it.
        let sizes = [
            ("desktop", egui::vec2(1280.0, 800.0), None, 1.0),
            ("phone", egui::vec2(390.0, 844.0), Some(PHONE_INSETS), 3.0),
        ];
        for (theme_name, theme) in [("light", egui::Theme::Light), ("dark", egui::Theme::Dark)] {
            for (name, size, insets, scale) in sizes {
                for (what, pin, form_open) in shots {
                    let mut behind = HostsScreen::default();
                    let frames = vec![vec![]; 4];
                    let picture = draw_as(&gpu, size, insets, theme, scale, &frames, |ui| {
                        if form_open {
                            open_one_time_pin_form(ui.ctx(), "4821");
                        }
                        let safe = ui.max_rect();
                        behind.show_behind(ui, &[], &Settings::default());
                        ui.scope_builder(egui::UiBuilder::new().max_rect(safe), |ui| {
                            let action = show(ui, "omarchy-desktop", "omarchy-desktop:57989", pin);
                            assert_eq!(action, Action::None);
                        });
                    });
                    assert!(!is_blank(&picture), "{name} {what} is blank");
                    let path = dir.join(format!("pair-{name}-{what}-{theme_name}.png"));
                    write_png(&picture, &path).unwrap();
                    eprintln!("wrote {}", path.display());
                }
            }
        }
    }
}
