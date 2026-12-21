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
use super::ui::shots::{Gpu, draw_as, draw_in, input_with};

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

/// The Host list as [`host_list`], in the light or dark `theme` at 2 pixels a point, during lumen's first search
/// (`searching`) or once it has ended.
#[allow(clippy::too_many_arguments)]
pub fn host_list_search(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    size: egui::Vec2,
    insets: MarginF32,
    theme: egui::Theme,
    searching: bool,
    rows: &[HostRow],
) -> RgbPicture {
    let gpu = Gpu::from_parts(device, queue);
    let mut screen = HostsScreen::default();
    screen.searching = searching;
    screen.looked = !searching;
    let mut settings = Settings::default();
    draw_as(&gpu, size, Some(insets), theme, 2.0, &SETTLE, |ui| {
        screen.show(ui, rows, &mut settings);
    })
}

/// One frame of [`HostListRun`]: what a screen reader finds on the screen (a label, or a text's own words) and
/// where, top to bottom, and whether the screen asked for another frame straight away.
pub struct HostListFrame {
    pub parts: Vec<(String, egui::Rect)>,
    /// Every text painted and where, a screen or sheet on its way in or out included (`parts` says where things
    /// take taps).
    pub painted: Vec<(String, egui::Rect)>,
    /// The colour of every filled circle painted, a row's dot included.
    pub dots: Vec<egui::Color32>,
    pub moving: bool,
}

impl HostListFrame {
    /// The rectangles of the parts called `label`.
    pub fn all(&self, label: &str) -> Vec<egui::Rect> {
        let named = self.parts.iter().filter(|(l, _)| l == label);
        named.map(|(_, r)| *r).collect()
    }
}

/// One Host list drawn frame after frame without a GPU, while the search, the rows and the finger change.
pub struct HostListRun {
    ctx: egui::Context,
    screen: HostsScreen,
    size: egui::Vec2,
    insets: MarginF32,
}

impl HostListRun {
    pub fn new(size: egui::Vec2, insets: MarginF32) -> Self {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        Self {
            ctx,
            screen: HostsScreen::default(),
            size,
            insets,
        }
    }

    /// The frame at `time` (seconds). A search that was running and no longer is has ended.
    pub fn frame(
        &mut self,
        time: f64,
        searching: bool,
        rows: &[HostRow],
        events: Vec<egui::Event>,
    ) -> HostListFrame {
        self.screen.looked |= self.screen.searching && !searching;
        self.screen.searching = searching;
        let mut settings = Settings::default();
        let raw = input_with(self.size, Some(self.insets), time, events);
        let mut out = self.ctx.run_ui(raw, |ui| {
            super::safe_area::inside(ui, |ui| {
                self.screen.show(ui, rows, &mut settings);
            });
            super::ui::transition::end_frame(ui.ctx());
        });
        let painted = painted(&out);
        let dots = dots(&out);
        std::mem::take(&mut out.textures_delta).clear();
        let nodes = out.platform_output.accesskit_update.map(|u| u.nodes);
        let mut parts: Vec<(String, egui::Rect)> = nodes
            .unwrap_or_default()
            .iter()
            .filter_map(|(_, node)| {
                let b = node.bounds()?;
                let label = node.label().or(node.value())?;
                let min = egui::pos2(b.x0 as f32, b.y0 as f32);
                let max = egui::pos2(b.x1 as f32, b.y1 as f32);
                Some((label.to_string(), egui::Rect::from_min_max(min, max)))
            })
            .collect();
        parts.sort_by(|a, b| a.1.top().total_cmp(&b.1.top()));
        let moving = out
            .viewport_output
            .values()
            .any(|v| v.repaint_delay.is_zero());
        HostListFrame {
            parts,
            painted,
            dots,
            moving,
        }
    }
}

/// Every text in `out` and where it is painted.
pub fn painted(out: &egui::FullOutput) -> Vec<(String, egui::Rect)> {
    fn add(shape: &egui::Shape, to: &mut Vec<(String, egui::Rect)>) {
        match shape {
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| add(s, to)),
            egui::Shape::Text(t) => to.push((t.galley.text().to_string(), t.visual_bounding_rect())),
            _ => {}
        }
    }
    let mut texts = Vec::new();
    for clipped in &out.shapes {
        add(&clipped.shape, &mut texts);
    }
    texts
}

/// The colour of every filled circle in `out`.
fn dots(out: &egui::FullOutput) -> Vec<egui::Color32> {
    fn add(shape: &egui::Shape, to: &mut Vec<egui::Color32>) {
        match shape {
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| add(s, to)),
            egui::Shape::Circle(c) => to.push(c.fill),
            _ => {}
        }
    }
    let mut fills = Vec::new();
    for clipped in &out.shapes {
        add(&clipped.shape, &mut fills);
    }
    fills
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
