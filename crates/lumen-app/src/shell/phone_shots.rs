//! Pictures of lumen's own phone screens drawn offscreen, for the phone layout check
//! (`crates/lumen-app/tests/phone_layout.rs`): the Host list and the Edge menu, laid out in a given safe area
//! as the app lays them out. Not part of the app; public only so that check can reach the private screens.

use egui::epaint::MarginF32;

use crate::config::Settings;
use crate::hosts::HostRow;
use crate::keymap::HostKeyboard;
use crate::mobile_keys::{ExtraKey, MobileKeys};
use crate::permissions::Refused;
use crate::server_commands::HostCommands;
use crate::snapshot::RgbPicture;
use crate::stats::StatsLevel;

use super::overlay::{combo_sheet, edge_menu, extra_keys, stats};
use super::ui::hosts::HostsScreen;
use super::ui::look::motion;
use super::ui::shots::{Gpu, draw_as, draw_in, input_with};

/// Three frames with no input, so the layout has settled.
const SETTLE: [Vec<egui::Event>; 3] = [vec![], vec![], vec![]];

/// A context on which things move, also on a machine whose system asks for less motion (GitHub's Macs do), so a
/// check of what moves gives the same answer everywhere.
pub fn moving_context() -> egui::Context {
    let ctx = egui::Context::default();
    motion::set_reduced(&ctx, false);
    ctx
}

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
        let ctx = moving_context();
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
        let _ = edge_menu::show(ui.ctx(), 0.0, &[], commands, &Refused::default());
    })
}

/// The action the Edge menu runs for a tap on its button called `label`, without a GPU.
pub fn edge_menu_action(size: egui::Vec2, label: &str) -> Option<lumen_input::Action> {
    let ctx = moving_context();
    let frame = |time: f64, events| {
        let mut tap = None;
        let mut out = ctx.run_ui(input_with(size, None, time, events), |ui| {
            tap = edge_menu::show(ui.ctx(), 0.0, &[], &HostCommands::default(), &Refused::default());
        });
        let texts = painted(&out);
        out.textures_delta.clear();
        (tap, texts)
    };
    // The menu has slid in by the last of these.
    let mut texts = Vec::new();
    for i in 0..3 {
        texts = frame(f64::from(i), vec![]).1;
    }
    let (_, rect) = texts.into_iter().find(|(text, _)| text == label)?;
    let button = |pressed| egui::Event::PointerButton {
        pos: rect.center(),
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    frame(3.0, vec![egui::Event::PointerMoved(rect.center())]);
    frame(3.1, vec![button(true)]);
    match frame(3.2, vec![button(false)]).0 {
        Some(edge_menu::EdgeMenuTap::Run(action)) => Some(action),
        _ => None,
    }
}

/// The dark panel of the Edge menu or an action sheet in `out`, where it is painted: the largest shape that is
/// filled with a gradient.
pub fn panel(out: &egui::FullOutput) -> Option<egui::Rect> {
    fn add(shape: &egui::Shape, to: &mut Vec<egui::Rect>) {
        match shape {
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| add(s, to)),
            egui::Shape::Mesh(m) => to.push(m.calc_bounds()),
            _ => {}
        }
    }
    let mut meshes = Vec::new();
    for clipped in &out.shapes {
        add(&clipped.shape, &mut meshes);
    }
    meshes
        .into_iter()
        .max_by(|a, b| a.area().total_cmp(&b.area()))
}

/// One frame of [`EdgeMenuRun`].
pub struct EdgeMenuFrame {
    /// Where the panel is painted, on its way in or out included.
    pub panel: Option<egui::Rect>,
    /// Every text painted and where.
    pub painted: Vec<(String, egui::Rect)>,
    /// What was tapped: a row's label, or "Close" for Cancel or beside the panel.
    pub tap: Option<String>,
    pub moving: bool,
}

/// The Edge menu drawn frame after frame without a GPU, as it opens, is tapped and closes.
pub struct EdgeMenuRun {
    ctx: egui::Context,
    size: egui::Vec2,
    insets: MarginF32,
}

impl EdgeMenuRun {
    pub fn new(size: egui::Vec2, insets: MarginF32) -> Self {
        Self {
            ctx: moving_context(),
            size,
            insets,
        }
    }

    /// The frame at `time` (seconds), the menu `open` or not and the soft keyboard `keyboard` points high.
    pub fn frame(
        &mut self,
        time: f64,
        open: bool,
        keyboard: f32,
        events: Vec<egui::Event>,
    ) -> EdgeMenuFrame {
        let raw = input_with(self.size, Some(self.insets), time, events);
        let (commands, refused) = (HostCommands::default(), Refused::default());
        let mut tap = None;
        let mut out = self.ctx.run_ui(raw, |ui| {
            if open {
                tap = edge_menu::show(ui.ctx(), keyboard, &[], &commands, &refused);
            }
            super::ui::transition::end_frame(ui.ctx());
        });
        std::mem::take(&mut out.textures_delta).clear();
        EdgeMenuFrame {
            panel: panel(&out),
            painted: painted(&out),
            tap: tap.map(|t| match t {
                edge_menu::EdgeMenuTap::Run(action) => edge_menu::label(action),
                edge_menu::EdgeMenuTap::Close => "Close".into(),
                other => format!("{other:?}"),
            }),
            moving: out
                .viewport_output
                .values()
                .any(|v| v.repaint_delay.is_zero()),
        }
    }
}

/// A part of the Stream screen that shows what the Host refuses.
#[derive(Clone, Copy, Debug)]
pub enum RefusedPart {
    /// The phone's Edge menu.
    EdgeMenu,
    /// The desktop's Key combo cheat sheet.
    CheatSheet,
    /// The phone's keyboard toolbar with the More keys open.
    MoreKeys,
}

fn show_refused(ctx: &egui::Context, part: RefusedPart, refused: &Refused) {
    let bindings = lumen_input::Bindings::default();
    match part {
        RefusedPart::EdgeMenu => {
            edge_menu::show(ctx, 0.0, &[], &HostCommands::default(), refused);
        }
        RefusedPart::CheatSheet => {
            combo_sheet::show(ctx, &bindings, &[], &HostCommands::default(), refused);
        }
        RefusedPart::MoreKeys => {
            let mut keys = MobileKeys::new();
            keys.toggle_soft_keyboard();
            keys.toggle_more();
            // Without the ways out of the Stream, which come first and take no refusal: the refused ones show then.
            let left = "[combos]\nquit = \"none\"\ndisconnect = \"none\"\n";
            let bindings = lumen_input::InputConfig::from_toml_str(left).expect("a bindings file");
            extra_keys::show(ctx, &keys, &bindings.combos, &[], 336.0, refused);
        }
    }
}

/// `part` with what the Host refuses, at 2 pixels a point.
pub fn refused(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    size: egui::Vec2,
    insets: MarginF32,
    part: RefusedPart,
    refused: &Refused,
) -> RgbPicture {
    let gpu = Gpu::from_parts(device, queue);
    let theme = egui::Theme::Light;
    draw_as(&gpu, size, Some(insets), theme, 2.0, &SETTLE, |ui| {
        show_refused(ui.ctx(), part, refused);
    })
}

/// Every text `part` paints, without a GPU.
pub fn refused_texts(size: egui::Vec2, part: RefusedPart, refused: &Refused) -> Vec<String> {
    let ctx = moving_context();
    let mut texts = Vec::new();
    for i in 0..SETTLE.len() {
        let raw = input_with(size, None, i as f64, vec![]);
        let mut out = ctx.run_ui(raw, |ui| show_refused(ui.ctx(), part, refused));
        texts = painted(&out).into_iter().map(|(text, _)| text).collect();
        out.textures_delta.clear();
    }
    texts
}

/// The phone's keyboard toolbar on a soft keyboard `keyboard` points high, `latched` pressed and the More keys
/// open and dragged `scroll` points to the left, at 2 pixels a point.
#[allow(clippy::too_many_arguments)]
pub fn more_keys(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    size: egui::Vec2,
    insets: MarginF32,
    keyboard: f32,
    latched: &[ExtraKey],
    scroll: f32,
) -> RgbPicture {
    let gpu = Gpu::from_parts(device, queue);
    let mut keys = MobileKeys::new();
    keys.toggle_soft_keyboard();
    keys.toggle_more();
    for &key in latched {
        keys.press(key, &mut HostKeyboard::default());
    }
    // One finger drags the upper row as far as asked; egui follows it past the screen's edge.
    let from = egui::pos2(size.x - 20.0, size.y - keyboard - 66.0);
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    let mut frames = SETTLE.to_vec();
    if scroll > 0.0 {
        let to = from - egui::vec2(scroll, 0.0);
        frames.push(vec![egui::Event::PointerMoved(from)]);
        frames.push(vec![button(from, true)]);
        frames.push(vec![egui::Event::PointerMoved(from.lerp(to, 0.5))]);
        frames.push(vec![egui::Event::PointerMoved(to)]);
        frames.extend(SETTLE);
        frames.push(vec![button(to, false), egui::Event::PointerGone]);
        // Dragged past its end, the row springs back over these.
        frames.extend(vec![vec![]; 60]);
    }
    let bindings = lumen_input::Bindings::default();
    let theme = egui::Theme::Light;
    draw_as(&gpu, size, Some(insets), theme, 2.0, &frames, |ui| {
        extra_keys::show(ui.ctx(), &keys, &bindings, &[], keyboard, &Refused::default());
    })
}
