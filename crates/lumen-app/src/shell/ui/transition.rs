//! Moves between lumen's own screens, as iOS 5 makes them: a pushed screen slides in from the right and back out
//! ([`pages`]), sheets slide up, the Edge menu slides in from the left, alerts pop and HUDs fade ([`Enter`]).
//!
//! * Every move can be turned round halfway: it goes back from where it is, never from an end ([`Motion::turn`]).
//! * Frames are asked for only while something moves.
//! * Nothing moves when the person asked their system for less motion ([`motion::reduced`]).
//! * A sheet, alert or HUD that is no longer drawn leaves by itself: [`end_frame`] goes on painting what it last
//!   showed, on its way out. It takes no taps then.

use std::sync::{Arc, Mutex};

use egui::emath::TSTransform;
use egui::epaint::ClippedShape;
use egui::layers::ShapeIdx;
use egui::{Color32, Context, Id, LayerId, Order, Rect, Sense, Ui, UiBuilder, vec2};

use super::look::mac2012::TOOLBAR;
use super::look::motion;

/// How long a push and a sheet's slide take, in seconds.
pub const MOVE: f64 = 0.35;
/// How long an alert's pop takes.
pub const POP: f64 = 0.4;

/// iOS's ease in and out, the curve `cubic-bezier(0.42, 0, 0.58, 1)`: how far a move is at `t`, both 0 to 1.
pub fn ease(t: f32) -> f32 {
    if t <= 0.0 || t >= 1.0 {
        return t.clamp(0.0, 1.0);
    }
    let bezier = |s: f32, a: f32, b: f32| {
        let r = 1.0 - s;
        3.0 * r * r * s * a + 3.0 * r * s * s * b + s * s * s
    };
    // The curve's parameter whose x is `t`, by halving: x only grows with it.
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..24 {
        let middle = (low + high) / 2.0;
        if bezier(middle, 0.42, 0.58) < t {
            low = middle;
        } else {
            high = middle;
        }
    }
    bezier((low + high) / 2.0, 0.0, 1.0)
}

/// Something on its way between 0 (away) and 1 (there), at an even pace; [`ease`] is put on top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    from: f32,
    to: f32,
    since: f64,
    /// How long the whole way takes, in seconds.
    secs: f64,
}

impl Motion {
    /// Starts at `from` towards `to` (0 or 1) at the time `now`.
    pub fn new(from: f32, to: f32, now: f64, secs: f64) -> Motion {
        Motion {
            from,
            to,
            since: now,
            secs,
        }
    }

    /// Where it is at `now`, 0 to 1.
    pub fn progress(&self, now: f64) -> f32 {
        let gone = ((now - self.since) / self.secs).clamp(0.0, 1.0) as f32;
        if self.to > self.from {
            (self.from + gone).min(self.to)
        } else {
            (self.from - gone).max(self.to)
        }
    }

    pub fn moving(&self, now: f64) -> bool {
        self.progress(now) != self.to
    }

    /// Heads for `to` from where it is at `now`.
    pub fn turn(&mut self, to: f32, now: f64) {
        *self = Motion::new(self.progress(now), to, now, self.secs);
    }

    /// With less motion asked for it is there at once.
    fn at_once_if_reduced(&mut self, ctx: &Context) {
        if motion::reduced(ctx) {
            self.from = self.to;
        }
    }
}

fn now(ctx: &Context) -> f64 {
    let time = ctx.input(|i| i.time);
    #[cfg(test)]
    let time = time * ctx.data(|d| d.get_temp(speed_id())).unwrap_or(1.0);
    time
}

#[cfg(test)]
fn speed_id() -> Id {
    Id::unique("lumen-move-speed")
}

/// Makes the moves in `ctx` run at `speed` times the clock, so pictures a second apart catch one halfway.
#[cfg(test)]
pub fn slow_down(ctx: &Context, speed: f64) {
    ctx.data_mut(|d| d.insert_temp(speed_id(), speed));
}

// ---- Pushed screens ----

/// What [`pages`] keeps between frames.
#[derive(Clone)]
struct Pages<P> {
    /// The page the person is on.
    page: P,
    /// The page still sliding away, if any.
    leaving: Option<P>,
    /// 0: the shallower of the two fills the screen; 1: the deeper one does.
    motion: Motion,
}

/// Shows `page`, and slides from the page shown before when it changed: a deeper one (`depth`) comes in from the
/// right, a shallower one from the left, pushing the other out. `draw` draws a page that fills the screen, ground
/// included; its last argument is false for the page sliding away, whose controls take nothing.
///
/// Taps count where things will be once the slide ends, so Back works during a push.
pub fn pages<P, R>(
    ui: &mut Ui,
    id: Id,
    page: P,
    depth: impl Fn(&P) -> u8,
    mut draw: impl FnMut(&mut Ui, &P, bool) -> R,
) -> R
where
    P: Clone + PartialEq + Send + Sync + 'static,
{
    let ctx = ui.ctx().clone();
    let now = now(&ctx);
    let mut state = ctx
        .data(|d| d.get_temp::<Pages<P>>(id))
        .unwrap_or_else(|| Pages {
            page: page.clone(),
            leaving: None,
            motion: Motion::new(1.0, 1.0, now, MOVE),
        });
    if state.page != page {
        let to = if depth(&page) > depth(&state.page) {
            1.0
        } else {
            0.0
        };
        if state.leaving.as_ref() == Some(&page) {
            state.motion.turn(to, now);
        } else {
            state.motion = Motion::new(1.0 - to, to, now, MOVE);
        }
        state.leaving = Some(std::mem::replace(&mut state.page, page));
        state.motion.at_once_if_reduced(&ctx);
    }
    if !state.motion.moving(now) {
        state.leaving = None;
    }
    ctx.data_mut(|d| d.insert_temp(id, state.clone()));

    let area = ui.max_rect();
    let width = ctx.viewport_rect().width();
    let along = ease(state.motion.progress(now));
    let mut slid = |ui: &mut Ui, page: &P, live: bool, by: f32| {
        let layer = ui.layer_id();
        let next = || ctx.graphics_mut(|g| g.entry(layer).next_idx());
        let start: ShapeIdx = next();
        // An id of its own, so the controls keep theirs whether or not another page is drawn too.
        let builder = UiBuilder::new()
            .scope_id(id.with(depth(page)))
            .max_rect(area);
        let out = ui.scope_builder(builder, |ui| draw(ui, page, live)).inner;
        if by != 0.0 {
            // Whole pixels, so text and hairlines stay sharp.
            let scale = ctx.pixels_per_point();
            let by = TSTransform::from_translation(vec2((by * scale).round() / scale, 0.0));
            let end = next();
            ctx.graphics_mut(|g| g.entry(layer).transform_range(start, end, by));
        }
        out
    };
    let Some(leaving) = &state.leaving else {
        return slid(ui, &state.page, true, 0.0);
    };
    ctx.request_repaint();
    let (shallow, deep) = (-along * width, (1.0 - along) * width);
    let (from, to) = if depth(&state.page) > depth(leaving) {
        (shallow, deep)
    } else {
        (deep, shallow)
    };
    slid(ui, leaving, false, from);
    shield(ui, id);
    slid(ui, &state.page, true, to)
}

/// Keeps taps, drags and the mouse from everything `ui` drew before.
pub fn shield(ui: &Ui, id: Id) {
    let screen = ui.ctx().viewport_rect();
    ui.interact(screen, id.with("shield"), Sense::click_and_drag());
}

// ---- Sheets, alerts and HUDs ----

/// How something over a screen comes and goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Enter {
    /// A sheet: up from below the screen, and down again.
    Slide,
    /// A sheet in the desktop's look: down from under the toolbar, and up again.
    Drop,
    /// The Edge menu: in from beyond the screen's left edge, and out again.
    FromLeft,
    /// An alert: it grows a little too large, a little too small, and settles. It fades out.
    Pop,
    /// A HUD: it fades in and out.
    Fade,
}

impl Enter {
    fn secs(self) -> f64 {
        match self {
            Enter::Pop => POP,
            Enter::Slide | Enter::Drop | Enter::FromLeft | Enter::Fade => MOVE,
        }
    }

    /// It only moves: it never fades, nor changes size.
    fn slides(self) -> bool {
        matches!(self, Enter::Slide | Enter::Drop | Enter::FromLeft)
    }

    /// How much of it shows, 0 to 1, on its way in.
    fn opacity(self, progress: f32) -> f32 {
        match self {
            Enter::Slide | Enter::Drop | Enter::FromLeft => 1.0,
            Enter::Pop => (progress * 4.0).min(1.0),
            Enter::Fade => ease(progress),
        }
    }

    /// Where it is painted, from `rect`, where it ends up.
    fn place(self, progress: f32, rect: Rect, screen: Rect) -> TSTransform {
        match self {
            _ if progress >= 1.0 => TSTransform::IDENTITY,
            Enter::Slide => {
                let below = (screen.bottom() - rect.top()).max(0.0);
                TSTransform::from_translation(vec2(0.0, (1.0 - ease(progress)) * below))
            }
            Enter::Drop => {
                TSTransform::from_translation(vec2(0.0, (ease(progress) - 1.0) * rect.height()))
            }
            Enter::FromLeft => {
                let beyond = (rect.right() - screen.left()).max(0.0);
                TSTransform::from_translation(vec2((ease(progress) - 1.0) * beyond, 0.0))
            }
            Enter::Pop => {
                let centre = rect.center().to_vec2();
                let scale = pop_scale(progress);
                TSTransform::new(centre * (1.0 - scale), scale)
            }
            Enter::Fade => TSTransform::IDENTITY,
        }
    }
}

/// An alert's size on its way in, 1 being its own.
pub fn pop_scale(progress: f32) -> f32 {
    /// Each part of the pop: when it ends and the size it ends at.
    const PARTS: [(f32, f32); 4] = [(0.0, 0.5), (0.5, 1.1), (0.75, 0.95), (1.0, 1.0)];
    for pair in PARTS.windows(2) {
        let ((start, from), (end, to)) = (pair[0], pair[1]);
        if progress <= end {
            return egui::lerp(from..=to, ease((progress - start) / (end - start)));
        }
    }
    1.0
}

/// One sheet, alert or HUD, while it is up and on its way out.
struct Over {
    id: Id,
    enter: Enter,
    motion: Motion,
    /// The pass it was last drawn in.
    seen: u64,
    /// Where its motion was when it was no longer drawn: it is on its way out.
    left_at: Option<f32>,
    /// How far in it was when it first left: until it is that far in again it keeps that size and only fades, so
    /// an alert that comes back while it fades does not jump.
    held: Option<f32>,
    /// The black over the screen behind it, as strong as it gets (an alpha).
    dim: u8,
    /// What it last painted, and where.
    layer: Option<LayerId>,
    shapes: Vec<ClippedShape>,
    rect: Rect,
}

/// Every one that is up or leaving, kept in egui's memory.
type Overs = Arc<Mutex<Vec<Over>>>;

fn with_overs<R>(ctx: &Context, f: impl FnOnce(&mut Vec<Over>) -> R) -> R {
    let id = Id::unique("lumen-overs");
    let overs = ctx.data_mut(|d| d.get_temp_mut_or_default::<Overs>(id).clone());
    let mut overs = overs.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut overs)
}

/// `id` is drawn in this frame: how far in it is, 0 to 1. The first time it starts to come in; one on its way out
/// turns round. And [`Over::held`], while that counts.
fn coming_in(ctx: &Context, id: Id, enter: Enter) -> (f32, Option<f32>) {
    let (now, pass) = (now(ctx), ctx.cumulative_pass_nr());
    let (progress, held, moving) = with_overs(ctx, |overs| {
        let at = match overs.iter().position(|o| o.id == id) {
            Some(at) => at,
            None => {
                overs.push(Over {
                    id,
                    enter,
                    motion: Motion::new(0.0, 1.0, now, enter.secs()),
                    seen: pass,
                    left_at: None,
                    held: None,
                    dim: 0,
                    layer: None,
                    shapes: Vec::new(),
                    rect: Rect::NOTHING,
                });
                overs.len() - 1
            }
        };
        let over = &mut overs[at];
        if over.left_at.take().is_some() {
            over.motion.turn(1.0, now);
        } else if over.seen + 1 < pass {
            over.motion = Motion::new(0.0, 1.0, now, enter.secs());
            over.held = None;
        }
        over.motion.at_once_if_reduced(ctx);
        over.seen = pass;
        let progress = over.motion.progress(now);
        over.held = over.held.filter(|&held| progress < held);
        (progress, over.held, over.motion.moving(now))
    });
    if moving {
        ctx.request_repaint();
    }
    (progress, held)
}

/// The opacity `id` is drawn with in this frame.
pub(super) fn opacity(ctx: &Context, id: Id, enter: Enter) -> f32 {
    match coming_in(ctx, id, enter) {
        (progress, Some(held)) if !enter.slides() => {
            enter.opacity(held) * ease(progress) / ease(held)
        }
        (progress, _) => enter.opacity(progress),
    }
}

/// What of the dropping sheet `id`, `height` points high, is out from under the toolbar in this frame, before
/// [`place`] moves it.
pub(super) fn below_toolbar(ctx: &Context, id: Id, height: f32) -> Rect {
    let (progress, _) = coming_in(ctx, id, Enter::Drop);
    let mut clip = ctx.viewport_rect();
    clip.min.y += TOOLBAR + (1.0 - ease(progress)) * height;
    clip.max.y += height;
    clip
}

/// The alpha of the black behind `id` in this frame, `dim` once it is there.
pub(super) fn dim(ctx: &Context, id: Id, enter: Enter, dim: u8) -> u8 {
    let (progress, _) = coming_in(ctx, id, enter);
    with_overs(ctx, |overs| {
        if let Some(over) = overs.iter_mut().find(|o| o.id == id) {
            over.dim = dim;
        }
    });
    (f32::from(dim) * ease(progress)) as u8
}

/// `id` was drawn on `layer`, at `rect`: moves it (and where it takes taps) to where it is in this frame.
pub(super) fn place(ctx: &Context, id: Id, enter: Enter, layer: LayerId, rect: Rect) {
    let at = match coming_in(ctx, id, enter) {
        (_, Some(held)) if !enter.slides() => held,
        (progress, _) => progress,
    };
    ctx.set_transform_layer(layer, enter.place(at, rect, ctx.viewport_rect()));
    let shapes = ctx.graphics(|g| {
        g.get(layer)
            .map(|list| list.all_entries().cloned().collect())
            .unwrap_or_default()
    });
    with_overs(ctx, |overs| {
        if let Some(over) = overs.iter_mut().find(|o| o.id == id) {
            (over.layer, over.shapes, over.rect) = (Some(layer), shapes, rect);
        }
    });
}

/// Ends a frame, after everything in it is drawn: what is over the screen no more goes on leaving.
pub fn end_frame(ctx: &Context) {
    let (now, pass) = (now(ctx), ctx.cumulative_pass_nr());
    let screen = ctx.viewport_rect();
    let paint = |over: &Over, left_at: f32| {
        let progress = over.motion.progress(now);
        let layer = LayerId::new(Order::Middle, over.id.with("leaving"));
        let mut painter = ctx.layer_painter(layer);
        painter.set_clip_rect(screen);
        let dim = (f32::from(over.dim) * ease(progress)) as u8;
        painter.rect_filled(screen, 0.0, Color32::from_black_alpha(dim));
        let (place, opacity) = match over.enter {
            Enter::Slide | Enter::Drop | Enter::FromLeft => {
                (over.enter.place(progress, over.rect, screen), 1.0)
            }
            // An alert fades at the size it had.
            Enter::Pop | Enter::Fade => (
                over.enter
                    .place(over.held.unwrap_or(left_at), over.rect, screen),
                ease(progress) / ease(left_at),
            ),
        };
        painter.set_opacity(opacity);
        for shape in &over.shapes {
            let mut clip = place * shape.clip_rect;
            if over.enter == Enter::Drop {
                clip.min.y = clip.min.y.max(screen.top() + TOOLBAR);
            }
            painter.set_clip_rect(clip);
            let mut moved = shape.shape.clone();
            moved.transform(place);
            painter.add(moved);
        }
    };
    let leaving = with_overs(ctx, |overs| {
        overs.retain_mut(|over| {
            if over.seen == pass {
                return true;
            }
            let left_at = *over.left_at.get_or_insert_with(|| {
                over.motion.turn(0.0, now);
                over.motion.at_once_if_reduced(ctx);
                if let Some(layer) = over.layer {
                    ctx.set_transform_layer(layer, TSTransform::IDENTITY);
                }
                let progress = over.motion.progress(now);
                over.held.get_or_insert(progress);
                progress
            });
            if !over.motion.moving(now) {
                return false;
            }
            paint(over, left_at);
            true
        });
        overs.iter().any(|o| o.left_at.is_some())
    });
    if leaving {
        ctx.request_repaint();
    }
}
