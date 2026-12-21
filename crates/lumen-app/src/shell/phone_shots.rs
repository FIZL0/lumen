//! Pictures of lumen's own phone screens drawn offscreen, for the phone layout check
//! (`crates/lumen-app/tests/phone_layout.rs`): the Host list and the Edge menu, laid out in a given safe area
//! as the app lays them out. Not part of the app; public only so that check can reach the private screens.

use egui::epaint::MarginF32;

use crate::config::Settings;
use crate::hosts::HostRow;
use crate::server_commands::HostCommands;
use crate::snapshot::RgbPicture;
use crate::stats::StatsLevel;

use super::overlay::{edge_menu, stats};
use super::ui::hosts::HostsScreen;
use super::ui::shots::{Gpu, draw_in};

/// Three frames with no input, so the layout has settled.
const SETTLE: [Vec<egui::Event>; 3] = [vec![], vec![], vec![]];

/// The Host list with `rows`, on a `size` screen (points, drawn one pixel a point) whose safe area leaves
/// `insets` free.
pub fn host_list(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    size: egui::Vec2,
    insets: MarginF32,
    rows: &[HostRow],
) -> RgbPicture {
    let gpu = Gpu::from_parts(device, queue);
    let mut screen = HostsScreen::default();
    let mut settings = Settings::default();
    draw_in(&gpu, size, Some(insets), &SETTLE, |ui| {
        screen.show(ui, rows, &mut settings);
    })
}

/// A started Stream's overlay with the stats off and the notice `text` showing, on a `size` screen whose safe
/// area leaves `insets` free.
pub fn stream_notice(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    size: egui::Vec2,
    insets: MarginF32,
    text: &str,
) -> RgbPicture {
    let gpu = Gpu::from_parts(device, queue);
    draw_in(&gpu, size, Some(insets), &SETTLE, |ui| {
        stats::show(ui.ctx(), StatsLevel::Off, None, "", "", 0, true, Some(text));
    })
}

/// The open Edge menu on a `size` screen whose safe area leaves `insets` free.
pub fn edge_menu(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    size: egui::Vec2,
    insets: MarginF32,
) -> RgbPicture {
    edge_menu_with(device, queue, size, insets, &HostCommands::default())
}

/// The open Edge menu, as [`edge_menu`], listing an Apollo Host's `commands` (or its question, when asking).
pub fn edge_menu_with(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    size: egui::Vec2,
    insets: MarginF32,
    commands: &HostCommands,
) -> RgbPicture {
    let gpu = Gpu::from_parts(device, queue);
    draw_in(&gpu, size, Some(insets), &SETTLE, |ui| {
        let _ = edge_menu::show(ui.ctx(), commands);
    })
}
