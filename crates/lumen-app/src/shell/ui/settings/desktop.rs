//! The settings in the desktop's look (concept K4, option A): each section is an entry of the source list, and its
//! settings are a form in the pane, with pop-up buttons and checkboxes. The same settings as the phone's Settings
//! screen, in the same words.

use egui::Ui;

use super::*;
use crate::shell::ui::look::mac2012::{self as mac, Kind};

/// An entry under SETTINGS in the source list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    /// Display, quality and sound.
    Stream,
    Keys,
    Clipboard,
    Finding,
}

impl Section {
    pub const ALL: [Section; 4] = [
        Section::Stream,
        Section::Keys,
        Section::Clipboard,
        Section::Finding,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Section::Stream => "Stream",
            Section::Keys => "Keys",
            Section::Clipboard => "Clipboard",
            Section::Finding => "Finding computers",
        }
    }
}

/// Draws a section's settings; true when one changed. Not `live`, something lies over the pane: Escape is not its.
pub fn pane(ui: &mut Ui, section: Section, s: &mut Settings, live: bool) -> bool {
    let before = s.clone();
    if section == Section::Keys && let Some(page) = host_combos::open(ui.ctx()) {
        combos_page(ui, page, s, live);
        return *s != before;
    }
    ui.heading(section.title());
    ui.add_space(4.0);
    mac::rule(ui);
    match section {
        Section::Stream => stream(ui, s),
        Section::Keys => keys(ui, s),
        Section::Clipboard => {
            ui.add_space(8.0);
            mac::form_row(ui, "Clipboard", |ui| {
                mac::checkbox(ui, &mut s.clipboard_sync, "Clipboard sync")
            });
            mac::form_note(ui, CLIPBOARD_NOTE);
        }
        Section::Finding => {
            ui.add_space(8.0);
            mac::form_row(ui, "Look on", |ui| mac::checkbox(ui, &mut s.discover_lan, "Local network"));
            mac::form_row(ui, "", |ui| mac::checkbox(ui, &mut s.discover_tailscale, "Tailscale"));
        }
    }
    *s != before
}

/// A line with a pop-up button.
fn popup_row<T: Copy + PartialEq>(
    ui: &mut Ui,
    name: &str,
    value: &mut T,
    choices: &[T],
    text: impl Fn(T) -> String,
) {
    mac::form_row(ui, name, |ui| mac::popup(ui, name, value, choices, text));
}

fn stream(ui: &mut Ui, s: &mut Settings) {
    mac::form_head(ui, "Display");
    let title = ChoiceList::Resolution.title();
    popup_row(ui, title, &mut s.resolution, &resolutions(), resolution_text);
    mac::form_row(ui, "Portrait", |ui| {
        mac::segmented(ui, &mut s.portrait, &PortraitChoice::ALL.map(|c| (c, c.label())));
    });
    let title = ChoiceList::FrameRate.title();
    popup_row(ui, title, &mut s.fps, FrameRateChoice::SHOWN, FrameRateChoice::label);
    mac::form_row(ui, "Scaling", |ui| {
        mac::segmented(ui, &mut s.scaling, &ScalingChoice::ALL.map(|c| (c, c.label())));
    });
    mac::form_row(ui, "", |ui| mac::checkbox(ui, &mut s.virtual_display, "Virtual display"));
    mac::form_note(
        ui,
        "Asks Apollo for a display sized to the Stream. Each computer can keep its own choice.",
    );

    mac::form_head(ui, "Quality");
    mac::form_row(ui, "Codec", |ui| {
        mac::segmented(ui, &mut s.codec, &CODECS.map(|c| (c, codec_text(c))));
    });
    mac::form_row(ui, "Colour", |ui| {
        mac::segmented(ui, &mut s.chroma, &CHROMAS.map(|c| (c, chroma_text(c))));
    });
    mac::form_note(ui, CHROMA_NOTE);
    let mut auto = s.bitrate_kbps == 0;
    let changed = mac::form_row(ui, "Bitrate", |ui| mac::checkbox(ui, &mut auto, "Automatic bitrate"));
    if changed {
        s.bitrate_kbps = if auto { 0 } else { FIRST_BITRATE };
    }
    if !auto {
        mac::form_row(ui, "", |ui| {
            let size = egui::vec2(360.0_f32.min(ui.available_width()), mac::CONTROL);
            let layout = egui::Layout::left_to_right(egui::Align::Center);
            ui.allocate_ui_with_layout(size, layout, |ui| bitrate_slider(ui, &mut s.bitrate_kbps));
        });
    }

    mac::form_head(ui, "Sound");
    mac::form_row(ui, "", |ui| mac::checkbox(ui, &mut s.audio, "Play sound"));
}

fn keys(ui: &mut Ui, s: &mut Settings) {
    ui.add_space(8.0);
    let title = ChoiceList::KeyComboPrefix.title();
    popup_row(ui, title, &mut s.combo_prefix, &prefixes(), prefix_text);
    mac::form_row(ui, "Input grab", |ui| {
        mac::segmented(ui, &mut s.input_grab, &GrabChoice::ALL.map(|c| (c, c.label())));
    });
    mac::form_row(ui, GRAB_MOUSE, |ui| {
        mac::segmented(ui, &mut s.grab_mouse, &MouseChoice::ALL.map(|c| (c, c.label())));
    });
    mac::form_note(ui, GRAB_MOUSE_NOTE);
    if COMMAND_KEY_SHOWN {
        mac::form_row(ui, COMMAND_KEY, |ui| {
            mac::segmented(ui, &mut s.command_key, &CommandChoice::ALL.map(|c| (c, c.label())));
        });
        mac::form_note(ui, command_key_note());
    }
    let title = ChoiceList::Touch.title();
    popup_row(ui, title, &mut s.touch, &TouchChoice::ALL, |c| c.label().to_string());
    let list = host_combos::Page::List;
    mac::form_row(ui, list.title(), |ui| {
        ui.label(host_combos::count_text(&s.host_combos));
        if mac::button(ui, "Edit…", Kind::Plain).clicked() {
            host_combos::set_open(ui.ctx(), Some(list));
        }
    });
}

/// The person's own Host key combos, or the page of one: the kit's pages, in the pane.
fn combos_page(ui: &mut Ui, page: host_combos::Page, s: &mut Settings, live: bool) {
    let mut back = live && look::back_pressed(ui.ctx());
    // As high as Save, a button of the kit.
    let bar = egui::vec2(ui.available_width(), look::TARGET);
    ui.allocate_ui_with_layout(bar, egui::Layout::left_to_right(egui::Align::Center), |ui| {
        let to = match page {
            host_combos::Page::List => "‹ Keys",
            host_combos::Page::Edit => "‹ Back",
        };
        back |= mac::button(ui, to, Kind::Plain).clicked();
        ui.heading(page.title());
        if page == host_combos::Page::Edit {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                host_combos::save_button(ui, &mut s.host_combos);
            });
        }
    });
    ui.add_space(4.0);
    mac::rule(ui);
    ui.scope(|ui| {
        look::style(ui);
        match page {
            host_combos::Page::List => host_combos::list(ui, &s.host_combos),
            host_combos::Page::Edit => host_combos::edit_page(ui, &mut s.host_combos, live),
        }
    });
    if back {
        host_combos::back(ui.ctx(), page);
    }
}
