//! The edge menu on the phone Stream screen (option A of docs/ux.md): a swipe in from the left edge
//! ([`crate::shell::touch::EdgeSwipe`]) opens a panel on the left with lumen's actions (end the Stream, next
//! display, stats, paste as typing, portrait). A tap on one runs it and closes the menu; a tap beside the panel
//! closes it.

use lumen_input::Action;

use crate::mobile_keys::MoreKey;
use crate::server_commands::{self, HostCommands};

/// What the person did with the edge menu in this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeMenuTap {
    /// Run this action; the menu closes.
    Run(Action),
    /// A tap in the Host commands part: ask about one, run it (the menu closes) or go back.
    HostCommand(server_commands::Tap),
    /// Tapped beside the panel: close the menu.
    Close,
}

/// The panel's width, in points.
pub const WIDTH: f32 = 240.0;
/// A row's height, in points: a thumb's size.
const ROW: f32 = 48.0;
/// The title and the space under it, in points (about).
const TITLE: f32 = 32.0;

/// The menu's actions, in order. Input grab and fullscreen mean nothing on a phone; Ctrl+Alt+Del is left out
/// until the shell can send it. Every action is here whether or not the person's bindings give it a Key combo.
pub fn actions() -> Vec<Action> {
    Action::ALL
        .into_iter()
        .filter(|a| {
            !matches!(
                a,
                Action::ToggleGrab | Action::ToggleFullscreen | Action::SendCtrlAltDel
            )
        })
        .collect()
}

/// A row's label: the ⋯ panel's name for the action.
pub fn label(action: Action) -> String {
    MoreKey::Combo(action).label()
}

/// Draws the open menu, with the Host's commands under lumen's actions (Apollo): what was tapped in this frame,
/// if anything. While a Host command's question is open, the panel shows only the question.
pub fn show(ctx: &egui::Context, host_commands: &HostCommands) -> Option<EdgeMenuTap> {
    let screen = ctx.content_rect();
    let mut tap = None;
    // A dimmed backdrop over the Stream; a tap on it closes the menu.
    egui::Area::new(egui::Id::unique("lumen-edge-menu-backdrop"))
        .fixed_pos(screen.min)
        .order(egui::Order::Middle)
        .show(ctx, |ui| {
            let (rect, response) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
            ui.painter()
                .rect_filled(rect, 0.0, egui::Color32::from_black_alpha(90));
            if response.clicked() {
                tap = Some(EdgeMenuTap::Close);
            }
        });
    egui::Area::new(egui::Id::unique("lumen-edge-menu"))
        .fixed_pos(screen.min)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.style_mut().visuals = egui::Visuals::dark();
            egui::Frame::new()
                .fill(egui::Color32::from_black_alpha(220))
                .inner_margin(egui::Margin::symmetric(8, 16))
                .show(ui, |ui| {
                    ui.set_width(WIDTH - 16.0);
                    ui.set_min_height(screen.height() - 32.0);
                    ui.label(egui::RichText::new("lumen").strong().size(18.0));
                    ui.add_space(8.0);
                    // With a Host's commands the rows can run past a phone held sideways: they scroll.
                    let rows_height = screen.height() - 32.0 - TITLE;
                    egui::ScrollArea::vertical()
                        .max_height(rows_height.max(ROW))
                        .show(ui, |ui| {
                            if host_commands.asking.is_none() {
                                for action in actions() {
                                    let button = egui::Button::new(
                                        egui::RichText::new(label(action)).size(17.0),
                                    )
                                    .min_size(egui::vec2(WIDTH - 16.0, ROW));
                                    if ui.add(button).clicked() {
                                        tap = Some(EdgeMenuTap::Run(action));
                                    }
                                }
                            }
                            if let Some(t) = host_commands.edge_menu(ui, WIDTH - 16.0, ROW) {
                                tap = Some(EdgeMenuTap::HostCommand(t));
                            }
                        });
                });
        });
    tap
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An upright phone, in points.
    const SCREEN: egui::Vec2 = egui::vec2(390.0, 844.0);

    fn frame(ctx: &egui::Context, events: Vec<egui::Event>) -> Option<EdgeMenuTap> {
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SCREEN)),
            events,
            ..Default::default()
        };
        let mut got = None;
        let mut out = ctx.run_ui(raw, |ui| got = show(ui.ctx(), &HostCommands::default()));
        out.textures_delta.clear();
        got
    }

    fn tap_at(ctx: &egui::Context, at: egui::Pos2) -> Option<EdgeMenuTap> {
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
            tap = tap.or(frame(ctx, events));
        }
        tap
    }

    #[test]
    fn lists_the_phone_actions() {
        assert_eq!(
            actions(),
            [
                Action::Quit,
                Action::NextDisplay,
                Action::ToggleStats,
                Action::PasteAsTyping,
                Action::TogglePortrait,
                Action::FitPicture,
            ]
        );
        assert_eq!(label(Action::Quit), "End Stream");
    }

    #[test]
    fn a_tap_on_a_row_runs_it_and_beside_the_panel_closes() {
        let ctx = egui::Context::default();
        frame(&ctx, vec![]);
        frame(&ctx, vec![]);
        // The first row (End Stream) sits below the title, inside the panel.
        assert_eq!(
            tap_at(&ctx, egui::pos2(100.0, 16.0 + 30.0 + ROW / 2.0)),
            Some(EdgeMenuTap::Run(Action::Quit))
        );
        assert_eq!(
            tap_at(&ctx, egui::pos2(WIDTH + 60.0, 400.0)),
            Some(EdgeMenuTap::Close)
        );
    }
}
