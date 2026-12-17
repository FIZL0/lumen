//! The pairing sheet: the PIN lumen chose, four big digits in boxes, with where to type them on the Host and
//! the Host's web page address to copy. When nobody sits at the Host, Apollo's one-time PIN can be typed here
//! instead (docs/ux.md, "Pairing"; concept K3, option B). It slides over the Host list.

use super::look;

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

/// Draws the sheet over `ui` (the safe area). `pin` is the PIN lumen chose; `None` while pairing with a
/// one-time PIN. `address` is the Host's (`host[:port]`), for its web page address. A tap beside the sheet
/// does nothing: only Cancel (or Escape) gives a pairing up.
pub fn show(ui: &mut egui::Ui, host: &str, address: &str, pin: Option<&str>) -> Action {
    let safe = ui.max_rect();
    let mut action = Action::None;
    if look::back_pressed(ui.ctx()) {
        action = Action::Cancel;
    }
    let id = egui::Id::unique("pair-sheet");
    let (inner, _outside) = look::sheet(ui, id, safe, |ui| {
        ui.vertical_centered(|ui| {
            ui.label(
                egui::RichText::new(format!("Pair with {host}"))
                    .size(20.0)
                    .strong(),
            );
            ui.add_space(12.0);
        });
        let Some(pin) = pin else {
            ui.vertical_centered(|ui| {
                look::spinner(ui);
                ui.label("Pairing with the one-time PIN…");
                ui.add_space(16.0);
            });
            return look::secondary(ui, "Cancel", false)
                .clicked()
                .then_some(Action::Cancel);
        };
        // With the one-time PIN form open, the PIN and its steps step aside: the sheet must stay short enough
        // for the soft keyboard.
        let form_open = ui
            .data(|d| d.get_temp::<OneTimePinForm>(form_id(pin)))
            .is_some_and(|f| f.open);
        let mut action = None;
        if !form_open {
            pin_boxes(ui, pin);
            ui.add_space(14.0);
            steps(ui, host, address);
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                look::spinner(ui);
                ui.label(
                    egui::RichText::new("Waiting for the computer…")
                        .color(ui.visuals().weak_text_color()),
                );
            });
            ui.add_space(14.0);
            if look::secondary(ui, "Cancel", false).clicked() {
                action = Some(Action::Cancel);
            }
            ui.add_space(8.0);
        }
        if let Some(a) = one_time_pin(ui, pin) {
            action = Some(a);
        }
        if form_open {
            ui.add_space(8.0);
            if look::secondary(ui, "Cancel", false).clicked() {
                action = Some(Action::Cancel);
            }
        }
        action
    });
    inner.unwrap_or(action)
}

/// The four digits, each in a box of its own. The boxes are dimmer than any text, so the digits stay the
/// tallest bright thing on the screen (scripts/iphone-check.sh reads them off a screenshot).
fn pin_boxes(ui: &mut egui::Ui, pin: &str) {
    let digits: Vec<char> = pin.chars().collect();
    let (w, h, gap) = (60.0, 72.0, 10.0);
    let total = digits.len() as f32 * w + (digits.len().saturating_sub(1)) as f32 * gap;
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), h), egui::Sense::hover());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Label,
            true,
            format!(
                "PIN {}",
                digits
                    .iter()
                    .map(|d| format!("{d} "))
                    .collect::<String>()
                    .trim_end()
            ),
        )
    });
    let box_fill = if ui.visuals().dark_mode {
        egui::Color32::from_gray(52)
    } else {
        egui::Color32::from_gray(228)
    };
    let mut x = rect.center().x - total / 2.0;
    for d in digits {
        let cell = egui::Rect::from_min_size(egui::pos2(x, rect.top()), egui::vec2(w, h));
        ui.painter().rect_filled(cell, 12.0, box_fill);
        ui.painter().text(
            cell.center(),
            egui::Align2::CENTER_CENTER,
            d,
            egui::FontId::monospace(46.0),
            ui.visuals().strong_text_color(),
        );
        x += w + gap;
    }
}

/// Where to type the PIN: the Host's web page, with its address to copy, then its PIN page.
fn steps(ui: &mut egui::Ui, host: &str, address: &str) {
    let page = web_page(address);
    ui.add(
        egui::Label::new(format!(
            "1. On {host}, open its web page (Sunshine or Apollo):"
        ))
        .wrap(),
    );
    ui.horizontal(|ui| {
        ui.add_space(18.0);
        ui.label(egui::RichText::new(&page).monospace().strong());
        if ui.button("Copy").clicked() {
            ui.ctx().copy_text(page.clone());
        }
    });
    ui.add(egui::Label::new("2. Go to PIN and type the four digits.").wrap());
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

/// "Use Apollo's one-time PIN": a button that opens the form in the sheet.
fn one_time_pin(ui: &mut egui::Ui, pin: &str) -> Option<Action> {
    let id = form_id(pin);
    let mut form: OneTimePinForm = ui.data_mut(|d| d.get_temp(id)).unwrap_or_default();
    let mut action = None;
    if !form.open {
        if look::secondary(ui, "Nobody there? Use Apollo's one-time PIN", false).clicked() {
            form.open = true;
        }
    } else {
        action = one_time_pin_form(ui, &mut form);
    }
    ui.data_mut(|d| d.insert_temp(id, form));
    action
}

fn one_time_pin_form(ui: &mut egui::Ui, form: &mut OneTimePinForm) -> Option<Action> {
    ui.add_space(6.0);
    ui.label(egui::RichText::new("Apollo's one-time PIN").strong());
    ui.add(
        egui::Label::new(
            egui::RichText::new(
                "On Apollo's web page, open PIN, then OTP Pairing: type a passphrase and press Generate PIN. \
                 Type both here within 3 minutes.",
            )
            .color(ui.visuals().weak_text_color()),
        )
        .wrap(),
    );
    ui.add_space(8.0);
    ui.label("One-time PIN");
    ui.add(
        egui::TextEdit::singleline(&mut form.pin)
            .char_limit(4)
            .min_size(egui::vec2(0.0, look::TARGET))
            .desired_width(f32::INFINITY),
    );
    ui.label("Passphrase");
    ui.add(
        egui::TextEdit::singleline(&mut form.passphrase)
            .password(true)
            .min_size(egui::vec2(0.0, look::TARGET))
            .desired_width(f32::INFINITY),
    );
    if let Some(error) = form.error {
        ui.colored_label(ui.visuals().error_fg_color, error);
    }
    ui.add_space(8.0);
    let mut action = None;
    if look::primary(ui, "Pair with the one-time PIN", true).clicked() {
        match check_one_time_pin(form.pin.trim(), &form.passphrase) {
            Ok(()) => {
                action = Some(Action::UseOneTimePin {
                    pin: form.pin.trim().to_string(),
                    passphrase: std::mem::take(&mut form.passphrase),
                });
                *form = OneTimePinForm::default();
            }
            Err(e) => form.error = Some(e),
        }
    }
    action
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::ui::shots::{PHONE, assert_inside, lay_out};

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

    #[test]
    fn pairing_sheet_fits_a_portrait_phone() {
        let (rects, safe) = lay_out(PHONE, |ui| {
            assert_eq!(
                show(
                    ui,
                    "a-desktop-with-a-very-long-hostname-indeed",
                    "a-desktop-with-a-very-long-hostname-indeed:57989",
                    Some("4821")
                ),
                Action::None
            );
        });
        assert_inside(&rects, safe);
    }
}

/// Pictures of the pairing sheet, drawn offscreen with egui-wgpu, for a look check by eye:
/// `LUMEN_SHOT_DIR=<dir> cargo test -p lumen-app --lib pair_screen_pictures -- --ignored`.
/// Ignored in the gate: it needs a GPU.
#[cfg(test)]
mod shot {
    use super::{Action, OneTimePinForm, form_id, show};
    use crate::shell::ui::shots::{PHONE, draw, gpu, shot_dir};
    use crate::snapshot::{is_blank, write_png};

    #[test]
    #[ignore = "needs a GPU; a look check by eye"]
    fn pair_screen_pictures() {
        let dir = shot_dir();
        let gpu = gpu();
        for (name, size) in [("desktop", egui::vec2(1000.0, 700.0)), ("phone", PHONE)] {
            let host = "omarchy-desktop";
            let shots = [
                ("pin", Some("4821"), false),
                ("one-time-pin-form", Some("4821"), true),
                ("one-time-pin-pairing", None, false),
            ];
            for (what, pin, form_open) in shots {
                let frames = [vec![], vec![], vec![], vec![]];
                let picture = draw(&gpu, size, &frames, |ui| {
                    if form_open && let Some(pin) = pin {
                        // As if "Nobody there? Use Apollo's one-time PIN" had been tapped.
                        ui.data_mut(|d| {
                            d.get_temp_mut_or_insert_with(form_id(pin), || OneTimePinForm {
                                open: true,
                                ..Default::default()
                            });
                        });
                    }
                    assert_eq!(show(ui, host, "omarchy-desktop:57989", pin), Action::None);
                });
                assert!(!is_blank(&picture), "{name} {what} is blank");
                let path = dir.join(format!("pair-{name}-{what}.png"));
                write_png(&picture, &path).unwrap();
                eprintln!("wrote {}", path.display());
            }
        }
    }
}
