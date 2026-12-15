//! The look of lumen's own screens (the Host list, the pairing sheet, the Settings screen): a grouped list in the
//! style of a phone's settings app, larger type, 44-point touch targets, and sheets that slide over a screen.
//! Concept K3, option B.

use egui::{
    Align, Align2, Color32, CornerRadius, FontId, Id, Layout, Order, Rect, Response, Sense, Stroke,
    TextStyle, Ui, UiBuilder, Vec2, pos2, vec2,
};

/// The smallest touch target, in points (Apple's and Android's guidance).
pub const TARGET: f32 = 44.0;
/// The content column's widest, so a desktop window does not stretch the rows across a wide screen.
const COLUMN: f32 = 620.0;
/// A sheet's widest.
const SHEET: f32 = 520.0;
/// Below this width (points) a sheet hangs from the bottom edge; at or above it, it is a centred dialog.
pub const NARROW_WIDTH: f32 = 560.0;

/// Larger type and 44-point targets for `ui` and its children.
pub fn apply(ui: &mut Ui) {
    let s = ui.style_mut();
    s.text_styles
        .insert(TextStyle::Heading, FontId::proportional(28.0));
    s.text_styles
        .insert(TextStyle::Body, FontId::proportional(17.0));
    s.text_styles
        .insert(TextStyle::Button, FontId::proportional(17.0));
    s.text_styles
        .insert(TextStyle::Small, FontId::proportional(13.0));
    s.text_styles
        .insert(TextStyle::Monospace, FontId::monospace(15.0));
    s.spacing.interact_size.y = TARGET;
    s.spacing.button_padding = vec2(12.0, 6.0);
    s.spacing.item_spacing = vec2(8.0, 6.0);
    // A tap on a row's text is a tap on the row, not the start of a text selection.
    s.interaction.selectable_labels = false;
}

/// The fill of a group of rows: a step lighter than the screen in dark mode, white in light mode.
fn group_fill(ui: &Ui) -> Color32 {
    if ui.visuals().dark_mode {
        Color32::from_gray(40)
    } else {
        Color32::WHITE
    }
}

/// The accent: a calm blue for primary buttons and pills.
pub fn accent(ui: &Ui) -> Color32 {
    if ui.visuals().dark_mode {
        Color32::from_rgb(64, 140, 255)
    } else {
        Color32::from_rgb(10, 110, 230)
    }
}

/// The dot of a Host that answered the last search.
pub const ONLINE: Color32 = Color32::from_rgb(90, 200, 120);

/// A column of at most [`COLUMN`] points, centred in `ui`.
pub fn column<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
    let space = ui.available_rect_before_wrap();
    if space.width() <= COLUMN {
        return body(ui);
    }
    let rect = Rect::from_min_size(
        pos2(space.center().x - COLUMN / 2.0, space.top()),
        vec2(COLUMN, space.height()),
    );
    ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
        ui.set_width(COLUMN);
        body(ui)
    })
    .inner
}

/// A group's heading: small, dimmed, above the group.
pub fn section(ui: &mut Ui, title: &str) {
    ui.add_space(14.0);
    ui.horizontal(|ui| {
        ui.add_space(14.0);
        ui.label(
            egui::RichText::new(title)
                .text_style(TextStyle::Small)
                .color(ui.visuals().weak_text_color()),
        );
    });
}

/// A dimmed note under a group.
pub fn note(ui: &mut Ui, text: &str) {
    ui.horizontal(|ui| {
        ui.add_space(14.0);
        ui.add(
            egui::Label::new(
                egui::RichText::new(text)
                    .text_style(TextStyle::Small)
                    .color(ui.visuals().weak_text_color()),
            )
            .wrap(),
        );
    });
}

/// Rows drawn inside one rounded group, with a thin line between them.
pub struct Group<'a> {
    pub ui: &'a mut Ui,
    rows: usize,
}

/// Draws a group of rows.
pub fn group<R>(ui: &mut Ui, body: impl FnOnce(&mut Group<'_>) -> R) -> R {
    egui::Frame::new()
        .fill(group_fill(ui))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::symmetric(14, 0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            body(&mut Group { ui, rows: 0 })
        })
        .inner
}

impl Group<'_> {
    /// Starts a row: a line above every row but the first.
    fn next(&mut self) {
        if self.rows > 0 {
            let (rect, _) = self
                .ui
                .allocate_exact_size(vec2(self.ui.available_width(), 1.0), Sense::hover());
            let colour = self.ui.visuals().weak_text_color().gamma_multiply(0.35);
            self.ui
                .painter()
                .hline(rect.x_range(), rect.center().y, Stroke::new(1.0, colour));
        }
        self.rows += 1;
    }

    /// A setting: its name on the left, its control (`add`) on the right.
    pub fn setting(&mut self, name: &str, add: impl FnOnce(&mut Ui)) {
        self.next();
        let width = self.ui.available_width();
        self.ui.allocate_ui_with_layout(
            vec2(width, TARGET),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_min_size(vec2(width, TARGET));
                ui.add(egui::Label::new(name).truncate());
                ui.with_layout(Layout::right_to_left(Align::Center), add);
            },
        );
    }

    /// A setting with an on/off switch; true when the person flipped it.
    pub fn toggle(&mut self, name: &str, on: &mut bool) -> bool {
        let mut changed = false;
        self.setting(name, |ui| changed = toggle(ui, on, name).changed());
        changed
    }

    /// Anything else as a row of its own (a slider, a spinner and a line of text), at least [`TARGET`] high.
    pub fn custom<R>(&mut self, add: impl FnOnce(&mut Ui) -> R) -> R {
        self.next();
        let width = self.ui.available_width();
        self.ui
            .allocate_ui_with_layout(
                vec2(width, TARGET),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.set_min_size(vec2(width, TARGET));
                    add(ui)
                },
            )
            .inner
    }

    /// A row that is one tap target: an optional icon, a title, an optional dimmed line under it, and what
    /// sits on its right (`trailing`, drawn from the right edge). `label` names it for screen readers.
    pub fn tap_row(
        &mut self,
        icon: Option<Icon>,
        title: &str,
        detail: Option<(&str, Option<Color32>)>,
        trailing: impl FnOnce(&mut Ui),
    ) -> Response {
        self.next();
        let height = if detail.is_some() { 60.0 } else { TARGET + 4.0 };
        let width = self.ui.available_width();
        let (rect, response) = self
            .ui
            .allocate_exact_size(vec2(width, height), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
        if response.is_pointer_button_down_on() || response.hovered() {
            let fill = self.ui.visuals().widgets.hovered.weak_bg_fill;
            self.ui.painter().rect_filled(
                rect.expand2(vec2(14.0, 0.0)),
                0.0,
                fill.gamma_multiply(0.6),
            );
        }
        let mut row = self.ui.new_child(
            UiBuilder::new()
                .max_rect(rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        if let Some(icon) = icon {
            let (spot, _) = row.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
            let colour = row.visuals().text_color();
            row.painter()
                .rect_filled(spot, 8.0, colour.gamma_multiply(0.12));
            paint_icon(row.painter(), spot.shrink(5.0), icon, colour);
            row.add_space(6.0);
        }
        row.with_layout(Layout::right_to_left(Align::Center), |ui| {
            trailing(ui);
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                // Lines of text, not 44-point targets: the row is the target.
                ui.spacing_mut().interact_size.y = 16.0;
                // Centre the one or two lines in the row.
                let lines = if detail.is_some() { 42.0 } else { 22.0 };
                ui.add_space(((height - lines) / 2.0).max(0.0));
                ui.add(egui::Label::new(egui::RichText::new(title).strong()).truncate());
                if let Some((text, dot)) = detail {
                    ui.horizontal(|ui| {
                        if let Some(dot) = dot {
                            let (spot, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
                            ui.painter().circle_filled(spot.center(), 3.5, dot);
                        }
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(text)
                                    .text_style(TextStyle::Small)
                                    .color(ui.visuals().weak_text_color()),
                            )
                            .truncate(),
                        );
                    });
                }
            });
        });
        response
    }
}

/// An on/off switch, 52 by 32 points inside a 44-point target.
pub fn toggle(ui: &mut Ui, on: &mut bool, name: &str) -> Response {
    let (rect, mut response) = ui.allocate_exact_size(vec2(56.0, TARGET), Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::Role::Switch, ui.is_enabled(), *on, name));
    let t = ui.ctx().animate_bool_responsive(response.id, *on);
    let track = Rect::from_center_size(rect.center(), vec2(50.0, 30.0));
    let off = ui.visuals().widgets.inactive.bg_fill;
    let fill = lerp_colour(off, ONLINE, t);
    ui.painter().rect_filled(track, 15.0, fill);
    let x = egui::lerp(track.left() + 15.0..=track.right() - 15.0, t);
    ui.painter()
        .circle_filled(pos2(x, track.center().y), 13.0, Color32::WHITE);
    response
}

fn lerp_colour(a: Color32, b: Color32, t: f32) -> Color32 {
    let mix = |x: u8, y: u8| egui::lerp(f32::from(x)..=f32::from(y), t).round() as u8;
    Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

/// A small rounded label on the right of a row ("Pair", "Wake"). Not a button of its own: the row is.
pub fn pill(ui: &mut Ui, text: &str, filled: bool) {
    let accent = accent(ui);
    let galley = ui.painter().layout_no_wrap(
        text.to_string(),
        FontId::proportional(15.0),
        if filled { Color32::WHITE } else { accent },
    );
    let size = galley.size() + vec2(24.0, 10.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    if filled {
        ui.painter().rect_filled(rect, size.y / 2.0, accent);
    } else {
        ui.painter()
            .rect_filled(rect, size.y / 2.0, accent.gamma_multiply(0.18));
    }
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, accent);
}

/// A full-width primary button.
pub fn primary(ui: &mut Ui, text: &str, enabled: bool) -> Response {
    let button = egui::Button::new(egui::RichText::new(text).strong().color(Color32::WHITE))
        .fill(accent(ui))
        .corner_radius(12.0)
        .min_size(vec2(ui.available_width(), TARGET + 4.0));
    centred(ui, |ui| ui.add_enabled(enabled, button))
}

/// Runs `add` in a layout that centres a button's text.
fn centred(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> Response) -> Response {
    ui.with_layout(Layout::top_down_justified(Align::Center), add)
        .inner
}

/// A spinner the size of a line of text (egui's own is as tall as a touch target).
pub fn spinner(ui: &mut Ui) {
    ui.add(egui::Spinner::new().size(18.0));
}

/// A full-width plain button; `danger` draws it in red (Forget).
pub fn secondary(ui: &mut Ui, text: &str, danger: bool) -> Response {
    let colour = if danger {
        ui.visuals().error_fg_color
    } else {
        accent(ui)
    };
    let button = egui::Button::new(egui::RichText::new(text).color(colour))
        .fill(group_fill(ui))
        .corner_radius(12.0)
        .min_size(vec2(ui.available_width(), TARGET + 4.0));
    centred(ui, |ui| ui.add(button))
}

/// The icons lumen draws itself, so they look the same with any font.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Gear,
    Plus,
    Back,
    Chevron,
    More,
    Computer,
    Refresh,
}

/// A 44-point round button with an icon; `label` names it for screen readers and on hover.
pub fn icon_button(ui: &mut Ui, icon: Icon, label: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(TARGET), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label));
    let colour = if ui.is_enabled() {
        accent(ui)
    } else {
        ui.visuals().weak_text_color()
    };
    if response.hovered() || response.is_pointer_button_down_on() {
        ui.painter()
            .circle_filled(rect.center(), 20.0, colour.gamma_multiply(0.15));
    }
    paint_icon(
        ui.painter(),
        Rect::from_center_size(rect.center(), Vec2::splat(22.0)),
        icon,
        colour,
    );
    response.on_hover_text(label)
}

/// The chevron at the end of a row that opens something.
pub fn chevron(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(14.0, 20.0), Sense::hover());
    paint_icon(
        ui.painter(),
        rect,
        Icon::Chevron,
        ui.visuals().weak_text_color(),
    );
}

/// Draws `icon` in `rect` with lines of `colour`.
pub fn paint_icon(painter: &egui::Painter, rect: Rect, icon: Icon, colour: Color32) {
    let stroke = Stroke::new(2.0, colour);
    let c = rect.center();
    let r = rect.width().min(rect.height()) / 2.0;
    match icon {
        Icon::Plus => {
            painter.line_segment([pos2(c.x - r, c.y), pos2(c.x + r, c.y)], stroke);
            painter.line_segment([pos2(c.x, c.y - r), pos2(c.x, c.y + r)], stroke);
        }
        Icon::Back => {
            let h = r * 0.9;
            painter.line_segment(
                [pos2(c.x + h * 0.4, c.y - h), pos2(c.x - h * 0.5, c.y)],
                stroke,
            );
            painter.line_segment(
                [pos2(c.x - h * 0.5, c.y), pos2(c.x + h * 0.4, c.y + h)],
                stroke,
            );
        }
        Icon::Chevron => {
            let h = r * 0.6;
            painter.line_segment(
                [pos2(c.x - h * 0.5, c.y - h), pos2(c.x + h * 0.5, c.y)],
                stroke,
            );
            painter.line_segment(
                [pos2(c.x + h * 0.5, c.y), pos2(c.x - h * 0.5, c.y + h)],
                stroke,
            );
        }
        Icon::More => {
            for dx in [-0.6, 0.0, 0.6] {
                painter.circle_filled(pos2(c.x + dx * r, c.y), 2.2, colour);
            }
        }
        Icon::Gear => {
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                let dir = vec2(a.cos(), a.sin());
                painter.line_segment([c + dir * r * 0.55, c + dir * r], Stroke::new(3.0, colour));
            }
            painter.circle_stroke(c, r * 0.6, stroke);
            painter.circle_stroke(c, r * 0.25, stroke);
        }
        Icon::Computer => {
            let screen = Rect::from_min_max(
                pos2(rect.left(), rect.top() + r * 0.1),
                pos2(rect.right(), rect.top() + r * 1.4),
            );
            painter.rect_stroke(
                screen,
                2.0,
                Stroke::new(1.6, colour),
                egui::StrokeKind::Inside,
            );
            painter.line_segment(
                [pos2(c.x, screen.bottom()), pos2(c.x, rect.bottom() - 1.0)],
                stroke,
            );
            painter.line_segment(
                [
                    pos2(c.x - r * 0.5, rect.bottom() - 1.0),
                    pos2(c.x + r * 0.5, rect.bottom() - 1.0),
                ],
                stroke,
            );
        }
        Icon::Refresh => {
            let shape = egui::epaint::PathShape::line(
                (0..=20)
                    .map(|i| {
                        let a = 0.4 + i as f32 / 20.0 * 5.2;
                        c + vec2(a.cos(), a.sin()) * r * 0.8
                    })
                    .collect(),
                stroke,
            );
            painter.add(shape);
            let end = c + vec2(5.6f32.cos(), 5.6f32.sin()) * r * 0.8;
            painter.line_segment([end, end + vec2(0.0, -r * 0.5)], stroke);
            painter.line_segment([end, end + vec2(-r * 0.5, 0.0)], stroke);
        }
    }
}

/// A screen's top bar: a large title on the left and `trailing` buttons on the right.
pub fn title_bar(ui: &mut Ui, title: &str, trailing: impl FnOnce(&mut Ui)) {
    let width = ui.available_width();
    ui.allocate_ui_with_layout(
        vec2(width, TARGET + 8.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_min_size(vec2(width, TARGET + 8.0));
            ui.add_space(4.0);
            ui.label(egui::RichText::new(title).heading().strong());
            ui.with_layout(Layout::right_to_left(Align::Center), trailing);
        },
    );
}

/// A pushed screen's top bar: a back button, a centred title. True when Back was tapped.
pub fn back_bar(ui: &mut Ui, title: &str) -> bool {
    let width = ui.available_width();
    let mut back = false;
    let (rect, _) = ui.allocate_exact_size(vec2(width, TARGET + 8.0), Sense::hover());
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        title,
        FontId::proportional(18.0),
        ui.visuals().strong_text_color(),
    );
    let mut bar = ui.new_child(
        UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    if icon_button(&mut bar, Icon::Back, "Back").clicked() {
        back = true;
    }
    back
}

/// Escape, or a Back key (Android's Back button comes through winit as the browser Back key).
pub fn back_pressed(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.key_pressed(egui::Key::Escape) || i.key_pressed(egui::Key::BrowserBack))
}

/// How a sheet was left this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dismiss {
    /// Still open.
    No,
    /// A tap on the dimmed screen around it, or Escape.
    Outside,
}

/// Draws a sheet over the screen: the screen behind is dimmed, and the sheet hangs from the bottom of the safe
/// area on a phone (or from its top while a text field in it has the keyboard, which would cover the bottom),
/// or sits in the middle of a wide window. `safe` is the safe area. `body` draws the sheet's content.
pub fn sheet<R>(ui: &Ui, id: Id, safe: Rect, body: impl FnOnce(&mut Ui) -> R) -> (R, Dismiss) {
    let ctx = ui.ctx().clone();
    let screen = ctx.content_rect();
    let mut dismiss = Dismiss::No;
    let veil_id = id.with("veil");
    // The dimming covers the whole screen, status bar too; only the safe area takes taps.
    let mut veil_painter = ctx.layer_painter(egui::LayerId::new(Order::Middle, veil_id));
    veil_painter.set_clip_rect(ctx.viewport_rect());
    veil_painter.rect_filled(ctx.viewport_rect(), 0.0, Color32::from_black_alpha(170));
    egui::Area::new(veil_id)
        .order(Order::Middle)
        .fixed_pos(safe.min)
        .constrain(false)
        .show(&ctx, |ui| {
            let veil = ui.allocate_rect(safe, Sense::click());
            if veil.clicked() {
                dismiss = Dismiss::Outside;
            }
        });
    if back_pressed(&ctx) {
        dismiss = Dismiss::Outside;
    }
    let narrow = safe.width() < NARROW_WIDTH;
    let typing = ctx.egui_wants_keyboard_input();
    let (align, offset) = if !narrow {
        (Align2::CENTER_CENTER, safe.center() - screen.center())
    } else if typing {
        (
            Align2::CENTER_TOP,
            vec2(
                safe.center().x - screen.center().x,
                safe.top() - screen.top() + 8.0,
            ),
        )
    } else {
        (
            Align2::CENTER_BOTTOM,
            vec2(
                safe.center().x - screen.center().x,
                safe.bottom() - screen.bottom() - 8.0,
            ),
        )
    };
    let width = (safe.width() - 16.0).min(SHEET);
    // The sheet's content is kept short enough for a phone screen: no scroll area, which would shrink to the
    // size the sheet had last frame.
    let shown = egui::Area::new(id)
        .order(Order::Foreground)
        .anchor(align, offset)
        .constrain_to(safe)
        .show(&ctx, |ui| {
            apply(ui);
            egui::Frame::new()
                .fill(ui.visuals().panel_fill)
                .corner_radius(CornerRadius::same(18))
                .inner_margin(egui::Margin::same(18))
                .shadow(ui.visuals().popup_shadow)
                .show(ui, |ui| {
                    ui.set_width(width - 36.0);
                    body(ui)
                })
                .inner
        });
    // The Area places itself by last frame's size: when the content grew or shrank (a form opened, the
    // keyboard moved it), draw once more so it sits where it should.
    let size_id = id.with("size");
    let size = shown.response.rect.size();
    if ctx.data(|d| d.get_temp::<Vec2>(size_id)) != Some(size) {
        ctx.data_mut(|d| d.insert_temp(size_id, size));
        ctx.request_repaint();
    }
    (shown.inner, dismiss)
}

/// A message across the top of a screen (an error, or "Paired with …").
pub fn banner(ui: &mut Ui, text: &str) {
    egui::Frame::new()
        .fill(Color32::from_rgb(230, 160, 90).gamma_multiply(0.18))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(
                egui::Label::new(egui::RichText::new(text).color(Color32::from_rgb(240, 180, 110)))
                    .wrap(),
            );
        });
}
