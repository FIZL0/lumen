//! The pairing screen: the PIN lumen chose, shown big, for the person to type on the Host. When nobody sits at
//! the Host, Apollo's one-time PIN can be typed here instead (docs/ux.md, "Pairing").

/// What the person did on the pairing screen.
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

/// The one-time PIN form, kept in egui's memory while the screen shows. Never logged.
#[derive(Clone, Default)]
struct OneTimePinForm {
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

/// Draws the screen. `pin` is the PIN lumen chose; `None` while pairing with a one-time PIN.
pub fn show(ui: &mut egui::Ui, host: &str, pin: Option<&str>) -> Action {
    let mut action = Action::None;
    ui.vertical_centered(|ui| {
        ui.add_space(ui.available_height() * 0.15);
        ui.heading(format!("Pairing with {host}"));
        ui.add_space(12.0);
        let Some(pin) = pin else {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Pairing with the one-time PIN…");
            });
            ui.add_space(16.0);
            if ui.button("Cancel").clicked() {
                action = Action::Cancel;
            }
            return;
        };
        ui.label("On the Host, open its web page (Sunshine or Apollo), go to PIN and type:");
        ui.add_space(16.0);
        ui.label(egui::RichText::new(pin).size(96.0).monospace().strong());
        ui.add_space(16.0);
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("Waiting for the Host…");
        });
        ui.add_space(16.0);
        if ui.button("Cancel").clicked() {
            action = Action::Cancel;
        }
        ui.add_space(24.0);
        egui::CollapsingHeader::new("Nobody at the Host? Use Apollo's one-time PIN")
            .id_salt("one-time-pin")
            .show(ui, |ui| {
                if let Some(a) = one_time_pin_form(ui) {
                    action = a;
                }
            });
    });
    action
}

fn one_time_pin_form(ui: &mut egui::Ui) -> Option<Action> {
    let id = ui.scope_id().with("one-time-pin-form");
    let mut form: OneTimePinForm = ui.data_mut(|d| d.get_temp(id)).unwrap_or_default();
    ui.label(
        "On Apollo's web page, open PIN, then OTP Pairing: type a passphrase and press Generate PIN. \
         Type both here within 3 minutes.",
    );
    ui.add_space(8.0);
    egui::Grid::new("one-time-pin-grid")
        .num_columns(2)
        .show(ui, |ui| {
            ui.label("One-time PIN");
            ui.add(
                egui::TextEdit::singleline(&mut form.pin)
                    .char_limit(4)
                    .desired_width(80.0),
            );
            ui.end_row();
            ui.label("Passphrase");
            ui.add(
                egui::TextEdit::singleline(&mut form.passphrase)
                    .password(true)
                    .desired_width(160.0),
            );
            ui.end_row();
        });
    if let Some(error) = form.error {
        ui.colored_label(ui.visuals().error_fg_color, error);
    }
    let mut action = None;
    if ui.button("Pair").clicked() {
        match check_one_time_pin(form.pin.trim(), &form.passphrase) {
            Ok(()) => {
                action = Some(Action::UseOneTimePin {
                    pin: form.pin.trim().to_string(),
                    passphrase: std::mem::take(&mut form.passphrase),
                });
                form = OneTimePinForm::default();
            }
            Err(e) => form.error = Some(e),
        }
    }
    ui.data_mut(|d| d.insert_temp(id, form));
    action
}

#[cfg(test)]
mod tests {
    use super::check_one_time_pin;

    #[test]
    fn one_time_pin_is_four_digits_and_passphrase_four_characters() {
        assert!(check_one_time_pin("4821", "abcd").is_ok());
        assert!(check_one_time_pin("482", "abcd").is_err());
        assert!(check_one_time_pin("48a1", "abcd").is_err());
        assert!(check_one_time_pin("48210", "abcd").is_err());
        assert!(check_one_time_pin("4821", "abc").is_err());
    }
}
