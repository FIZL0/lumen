//! The pairing sheet in the desktop's look (concept K4, option A): it drops from the toolbar, with its buttons at
//! the bottom right. The same PIN boxes, steps and one-time PIN form as the phone's.

use egui::{Label, RichText, TextEdit, Ui};

use super::*;
use crate::shell::ui::look::mac2012::{self as mac, Kind};

/// What is on the sheet, and what the person did there.
pub(super) fn sheet(ui: &mut Ui, host: &str, address: &str, pin: Pin<'_>) -> Option<Action> {
    mac::sheet_title(ui, &format!("Pair with {host}"));
    ui.add_space(10.0);
    match pin {
        Pin::OneTime => {
            waiting(ui, "Pairing with the one-time PIN…");
            mac::sheet_buttons(ui, cancel)
        }
        Pin::Making(digits) | Pin::Ready(digits) => {
            let id = form_id(digits);
            let mut form: OneTimePinForm = ui.data_mut(|d| d.get_temp(id)).unwrap_or_default();
            let action = if form.open {
                one_time_pin(ui, &mut form)
            } else {
                shown_pin(ui, host, address, pin, digits, &mut form)
            };
            ui.data_mut(|d| d.insert_temp(id, form));
            action
        }
    }
}

fn cancel(ui: &mut Ui) -> Option<Action> {
    let button = mac::button_at_least(ui, "Cancel", Kind::Plain, 80.0);
    button.clicked().then_some(Action::Cancel)
}

/// The PIN, and where to type it.
fn shown_pin(
    ui: &mut Ui,
    host: &str,
    address: &str,
    pin: Pin<'_>,
    digits: &str,
    form: &mut OneTimePinForm,
) -> Option<Action> {
    let line = boxes(ui, pin, digits);
    ui.add_space(6.0);
    waiting(ui, line);
    ui.add_space(10.0);
    let page = web_page(address);
    ui.add(Label::new(format!("1. On {host}, open its web page (Sunshine or Apollo):")).wrap());
    ui.horizontal(|ui| {
        ui.add_space(14.0);
        ui.add(Label::new(RichText::new(&page).monospace()).selectable(true));
        let copy = mac::button(ui, "Copy", Kind::Plain);
        if copy.on_hover_text(format!("Copy {page}")).clicked() {
            ui.ctx().copy_text(page.clone());
        }
    });
    ui.add(Label::new("2. Go to PIN and type the four digits.").wrap());
    mac::sheet_buttons(ui, |ui| {
        let action = cancel(ui);
        if mac::button(ui, "Nobody there? Use Apollo's one-time PIN", Kind::Plain).clicked() {
            form.open = true;
        }
        action
    })
}

/// The form for Apollo's one-time PIN. Return in a field sends it.
fn one_time_pin(ui: &mut Ui, form: &mut OneTimePinForm) -> Option<Action> {
    ui.add(Label::new(RichText::new(ONE_TIME_PIN_HELP).weak()).wrap());
    ui.add_space(6.0);
    let mut enter = false;
    let mut field = |ui: &mut Ui, name: &str, edit: TextEdit<'_>| {
        mac::form_row(ui, name, |ui| {
            let field = mac::text_field(ui, edit);
            enter |= field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        });
    };
    let pin = TextEdit::singleline(&mut form.pin).char_limit(4).hint_text("4 digits");
    field(ui, "One-time PIN", pin);
    let passphrase = TextEdit::singleline(&mut form.passphrase)
        .password(true)
        .hint_text("4 characters or more");
    field(ui, "Passphrase", passphrase);
    if let Some(error) = form.error {
        ui.colored_label(ui.visuals().error_fg_color, error);
    }
    mac::sheet_buttons(ui, |ui| {
        let pair = mac::button(ui, "Pair with the one-time PIN", Kind::Aqua).clicked();
        let sent = if pair || enter { send(form) } else { None };
        cancel(ui).or(sent)
    })
}
