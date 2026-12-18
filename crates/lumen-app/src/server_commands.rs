//! Host commands during a Stream: Apollo's named commands (such as "Lock screen" or "Sleep") that the Host's owner
//! set up, run on the Host on demand (docs/features.md item 12, `lumen_proto::server_commands`).
//!
//! * Desktop: the Key combo cheat sheet (the prefix held) lists the first nine with a digit; the prefix and that
//!   digit run the command. The chord is deliberate, so it asks nothing more.
//! * Phone: the edge menu lists them under "Host commands"; a tap asks "Run … on the Host?" in the panel, and
//!   Run sends it.
//!
//! Sunshine, an Apollo Host with no commands, and a Client without Apollo's `server_cmd` permission list none,
//! and then nothing here shows.

use lumen_input::{Bindings, Key};
use lumen_proto::ServerInfo;
use lumen_proto::server_commands::{self, HostCommand};

/// Digits 1 to 9: the desktop chord for the first nine commands.
const DIGITS: [Key; 9] = [
    Key::Digit1,
    Key::Digit2,
    Key::Digit3,
    Key::Digit4,
    Key::Digit5,
    Key::Digit6,
    Key::Digit7,
    Key::Digit8,
    Key::Digit9,
];

/// What a key event means for the Host commands (desktop).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyUse {
    /// The prefix and a digit: run this command. The key never reaches the Host.
    Run(u8),
    /// The repeat or release of a digit that ran a command: drop it.
    Swallow,
    /// Not for the Host commands: handle the key as usual.
    Pass,
}

/// A tap in the edge menu's Host commands (phone).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tap {
    /// A command's row: ask before running it.
    Ask(u8),
    /// Run, under the question.
    Run(u8),
    /// Cancel, under the question: back to the menu.
    Back,
}

/// One Stream's Host commands.
#[derive(Debug, Clone, Default)]
pub struct HostCommands {
    commands: Vec<HostCommand>,
    /// Desktop: the digit whose chord ran a command; its repeats and release are dropped.
    held: Option<Key>,
    /// Phone: the command whose question shows in the edge menu.
    pub asking: Option<u8>,
}

impl HostCommands {
    pub fn new(commands: Vec<HostCommand>) -> Self {
        Self {
            commands,
            ..Default::default()
        }
    }

    /// The commands the Host offers this Client.
    pub fn for_host(info: &ServerInfo) -> Self {
        Self::new(server_commands::list(info))
    }

    pub fn commands(&self) -> &[HostCommand] {
        &self.commands
    }

    fn name(&self, index: u8) -> Option<&str> {
        self.commands
            .iter()
            .find(|c| c.index == index)
            .map(|c| c.name.as_str())
    }

    /// The desktop chord's key for a command: digits 1 to 9 for the first nine, none after.
    pub fn digit(index: u8) -> Option<Key> {
        DIGITS.get(usize::from(index)).copied()
    }

    /// Desktop: a key event while streaming. `prefix_held` is true while exactly the prefix modifiers are held.
    /// A digit the person bound to a Key combo stays the Key combo's.
    pub fn key(
        &mut self,
        key: Key,
        pressed: bool,
        prefix_held: bool,
        bindings: &Bindings,
    ) -> KeyUse {
        if self.held == Some(key) {
            if !pressed {
                self.held = None;
                return KeyUse::Swallow;
            }
            if prefix_held {
                return KeyUse::Swallow;
            }
            // A press without the prefix: the release was lost (focus moved away); it is a fresh press.
            self.held = None;
        }
        if !pressed || !prefix_held || bindings.action_for(key).is_some() {
            return KeyUse::Pass;
        }
        let Some(index) = DIGITS.iter().position(|&d| d == key) else {
            return KeyUse::Pass;
        };
        let index = index as u8;
        if self.name(index).is_none() {
            return KeyUse::Pass;
        }
        self.held = Some(key);
        KeyUse::Run(index)
    }

    /// Desktop: the cheat sheet's Host commands section (nothing when there are none).
    pub fn sheet(&self, ui: &mut egui::Ui) {
        if self.commands.is_empty() {
            return;
        }
        ui.add_space(12.0);
        ui.label(egui::RichText::new("Host commands").strong());
        ui.add_space(4.0);
        egui::Grid::new("host-commands")
            .num_columns(2)
            .spacing([24.0, 6.0])
            .show(ui, |ui| {
                for command in &self.commands {
                    let Some(key) = Self::digit(command.index) else {
                        break;
                    };
                    ui.label(egui::RichText::new(key.name()).monospace().strong());
                    ui.label(&command.name);
                    ui.end_row();
                }
            });
    }

    /// Phone: the edge menu's Host commands, under its actions; while a question is open, the question instead.
    /// `width` and `row` are the panel's button size.
    pub fn edge_menu(&self, ui: &mut egui::Ui, width: f32, row: f32) -> Option<Tap> {
        let mut tap = None;
        if let Some(index) = self.asking {
            let name = self.name(index).unwrap_or("this command");
            ui.add_space(8.0);
            ui.label(egui::RichText::new(format!("Run “{name}” on the Host?")).size(17.0));
            ui.add_space(8.0);
            let button = |text: &str| {
                egui::Button::new(egui::RichText::new(text).size(17.0))
                    .min_size(egui::vec2(width, row))
            };
            if ui.add(button("Run")).clicked() {
                tap = Some(Tap::Run(index));
            }
            if ui.add(button("Cancel")).clicked() {
                tap = Some(Tap::Back);
            }
            return tap;
        }
        if self.commands.is_empty() {
            return None;
        }
        ui.add_space(12.0);
        ui.label(egui::RichText::new("Host commands").strong());
        ui.add_space(4.0);
        for command in &self.commands {
            let button = egui::Button::new(egui::RichText::new(&command.name).size(17.0))
                .min_size(egui::vec2(width, row));
            if ui.add(button).clicked() {
                tap = Some(Tap::Ask(command.index));
            }
        }
        tap
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A synthetic Apollo serverinfo reply listing two commands for a Client with every permission.
    const REPLY: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<root status_code="200">
<hostname>desk</hostname>
<appversion>7.1.431.-1</appversion>
<uniqueid>0123456789ABCDEF</uniqueid>
<ServerCommand>Lock screen</ServerCommand>
<ServerCommand>Sleep</ServerCommand>
<Permission>2097151</Permission>
<PairStatus>1</PairStatus>
<currentgame>0</currentgame>
</root>"#;

    fn commands() -> HostCommands {
        HostCommands::for_host(&ServerInfo::parse(REPLY).unwrap())
    }

    #[test]
    fn server_commands_from_the_hosts_reply() {
        let names: Vec<_> = commands()
            .commands()
            .iter()
            .map(|c| c.name.clone())
            .collect();
        assert_eq!(names, ["Lock screen", "Sleep"]);
        assert_eq!(HostCommands::digit(0), Some(Key::Digit1));
        assert_eq!(HostCommands::digit(9), None);
    }

    #[test]
    fn server_commands_prefix_and_digit_runs_once() {
        let mut c = commands();
        let b = Bindings::default();
        assert_eq!(c.key(Key::Digit2, true, true, &b), KeyUse::Run(1));
        // Key repeat and the release are dropped; the next press runs it again.
        assert_eq!(c.key(Key::Digit2, true, true, &b), KeyUse::Swallow);
        assert_eq!(c.key(Key::Digit2, false, true, &b), KeyUse::Swallow);
        assert_eq!(c.key(Key::Digit2, true, true, &b), KeyUse::Run(1));
    }

    #[test]
    fn server_commands_lost_release_does_not_eat_the_next_press() {
        let mut c = commands();
        let b = Bindings::default();
        assert_eq!(c.key(Key::Digit1, true, true, &b), KeyUse::Run(0));
        // The release never came (the window lost focus); a later plain press of 1 goes to the Host.
        assert_eq!(c.key(Key::Digit1, true, false, &b), KeyUse::Pass);
        assert_eq!(c.key(Key::Digit1, false, false, &b), KeyUse::Pass);
    }

    #[test]
    fn server_commands_leave_other_keys_alone() {
        let mut c = commands();
        let b = Bindings::default();
        // No prefix, no such command, not a digit.
        assert_eq!(c.key(Key::Digit1, true, false, &b), KeyUse::Pass);
        assert_eq!(c.key(Key::Digit3, true, true, &b), KeyUse::Pass);
        assert_eq!(c.key(Key::A, true, true, &b), KeyUse::Pass);
        assert_eq!(c.key(Key::Digit1, false, true, &b), KeyUse::Pass);
        // Sunshine: nothing.
        let mut none = HostCommands::default();
        assert_eq!(none.key(Key::Digit1, true, true, &b), KeyUse::Pass);
    }

    fn frame(ctx: &egui::Context, c: &HostCommands, events: Vec<egui::Event>) -> Option<Tap> {
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(390.0, 844.0),
            )),
            events,
            ..Default::default()
        };
        let mut got = None;
        let mut out = ctx.run_ui(raw, |ui| got = c.edge_menu(ui, 200.0, 48.0));
        out.textures_delta.clear();
        got
    }

    fn tap_on(ctx: &egui::Context, c: &HostCommands, text: &str) -> Option<Tap> {
        frame(ctx, c, vec![]);
        let at = find_text(ctx, c, text).expect("the button is drawn");
        let mut tap = None;
        for events in [
            vec![egui::Event::PointerMoved(at)],
            vec![egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Default::default(),
            }],
            vec![egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Default::default(),
            }],
            vec![egui::Event::PointerGone],
        ] {
            tap = tap.or(frame(ctx, c, events));
        }
        tap
    }

    /// Where the text `text` was drawn (the middle of its button), from egui's shapes.
    fn find_text(ctx: &egui::Context, c: &HostCommands, text: &str) -> Option<egui::Pos2> {
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(390.0, 844.0),
            )),
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw, |ui| {
            c.edge_menu(ui, 200.0, 48.0);
        });
        out.textures_delta.clear();
        out.shapes
            .into_iter()
            .find_map(|clipped| match clipped.shape {
                egui::Shape::Text(t) if t.galley.text() == text => {
                    Some(t.visual_bounding_rect().center())
                }
                _ => None,
            })
    }

    #[test]
    fn server_commands_edge_menu_asks_then_runs() {
        let ctx = egui::Context::default();
        let mut c = commands();
        assert_eq!(tap_on(&ctx, &c, "Sleep"), Some(Tap::Ask(1)));
        c.asking = Some(1);
        assert_eq!(tap_on(&ctx, &c, "Run"), Some(Tap::Run(1)));
        assert_eq!(tap_on(&ctx, &c, "Cancel"), Some(Tap::Back));
    }
}
