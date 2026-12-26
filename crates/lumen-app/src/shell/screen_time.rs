//! When the screen takes each picture lumen draws, from Metal's presented handler (iPhone only).
//!
//! wgpu keeps the drawables to itself, so the window's `CAMetalLayer` gets a subclass whose `nextDrawable` adds the
//! handler to each drawable it gives out. The [`Pacer`] hears of every picture, and a Stream's frame gets one debug
//! log line with the time it reached the screen. Elsewhere nothing is known: every redraw is drawn at once.

use std::time::Instant;

use super::pacing::{DRAW_ON_ARRIVAL, Pacer};
use crate::frame_times::FrameTimes;

#[cfg(target_os = "ios")]
pub use ios::watch;

/// The one window's pictures. Metal calls the handler on a thread of its own.
#[cfg_attr(not(target_os = "ios"), allow(dead_code))]
struct Watch {
    pacer: Pacer,
    /// The last picture drawn, and the Stream's frame in it with the time it was presented.
    last: u64,
    frames: Vec<(u64, FrameTimes, Instant)>,
    /// When the screen took the picture before.
    before: Option<Instant>,
}

static WATCH: std::sync::Mutex<Watch> = std::sync::Mutex::new(Watch {
    pacer: Pacer::new(),
    last: 0,
    frames: Vec::new(),
    before: None,
});

/// Asks the pacer of the window's Stream, with [`Pacer::frame`], [`Pacer::redraw`] or [`Pacer::ask`].
pub fn may_draw(ask: fn(&mut Pacer, Instant) -> bool) -> bool {
    ask(&mut WATCH.lock().unwrap().pacer, Instant::now())
}

/// [`Pacer::refresh_every`] for the window's Stream.
#[cfg_attr(not(target_os = "ios"), allow(dead_code))]
pub fn refresh_every(refresh: std::time::Duration) {
    WATCH.lock().unwrap().pacer.refresh_every(refresh);
}

/// [`Pacer::retry_at`] for the window's Stream.
pub fn retry_at() -> Option<Instant> {
    WATCH.lock().unwrap().pacer.retry_at()
}

/// The picture just presented, at `presented`, shows this Stream frame.
pub fn shows(times: FrameTimes, presented: Instant) {
    if DRAW_ON_ARRIVAL {
        let mut w = WATCH.lock().unwrap();
        let id = w.last;
        w.frames.push((id, times, presented));
    }
}

#[cfg(target_os = "ios")]
mod ios {
    use std::ptr::NonNull;
    use std::time::{Duration, Instant};

    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject, ClassBuilder, ProtocolObject};
    use objc2::{ClassType, msg_send, sel};
    use objc2_metal::MTLDrawable;
    use objc2_quartz_core::{CACurrentMediaTime, CAMetalDrawable, CAMetalLayer};

    use super::{DRAW_ON_ARRIVAL, WATCH};

    /// Hears of every picture `surface` shows from now on. Not in the Simulator, whose drawables do not know
    /// `addPresentedHandler`: calling it stops the app.
    pub fn watch(surface: &wgpu::Surface<'static>) {
        if !DRAW_ON_ARRIVAL {
            return;
        }
        // SAFETY: the layer is only given a subclass, nothing of wgpu's is destroyed.
        let Some(surface) = (unsafe { surface.as_hal::<wgpu::hal::api::Metal>() }) else {
            return;
        };
        let layer = surface.render_layer().lock();
        let object: &AnyObject = &layer;
        let name = c"LumenWatchedMetalLayer";
        let class = AnyClass::get(name).or_else(|| {
            let mut builder = ClassBuilder::new(name, object.class())?;
            // SAFETY: the method has nextDrawable's signature, and gives back an autoreleased object as it does.
            unsafe {
                builder.add_method(
                    sel!(nextDrawable),
                    next_drawable as unsafe extern "C-unwind" fn(_, _) -> _,
                );
            }
            Some(builder.register())
        });
        let Some(class) = class else { return };
        // A second window's layer (none on iOS today) must be of the class the first one had.
        if class.superclass() == Some(object.class()) {
            // SAFETY: a direct subclass with no instance variables, whose one method is compatible.
            unsafe { AnyObject::set_class(object, class) };
        }
    }

    unsafe extern "C-unwind" fn next_drawable(
        layer: &CAMetalLayer,
        _: objc2::runtime::Sel,
    ) -> *mut ProtocolObject<dyn CAMetalDrawable> {
        // SAFETY: `layer` is of our class, whose superclass has nextDrawable.
        let drawable: Option<Retained<ProtocolObject<dyn CAMetalDrawable>>> = unsafe {
            let above = (*(layer as *const CAMetalLayer).cast::<AnyObject>())
                .class()
                .superclass()
                .unwrap_or(CAMetalLayer::class());
            msg_send![super(layer, above), nextDrawable]
        };
        let Some(drawable) = drawable else {
            return std::ptr::null_mut();
        };
        let id = {
            let mut w = WATCH.lock().unwrap();
            w.last = w.pacer.drawn(Instant::now());
            w.last
        };
        let handler = RcBlock::new(move |d: NonNull<ProtocolObject<dyn MTLDrawable>>| {
            // SAFETY: Metal hands the handler its drawable.
            taken(id, unsafe { d.as_ref() }.presentedTime());
        });
        // SAFETY: a valid block, which Metal copies.
        unsafe { drawable.addPresentedHandler(RcBlock::as_ptr(&handler)) };
        Retained::autorelease_return(drawable)
    }

    /// The screen took picture `id` at `at` (Core Animation's clock), or dropped it (0).
    fn taken(id: u64, at: f64) {
        // Core Animation and `Instant` count on the same clock, from different starts.
        let ago = Duration::try_from_secs_f64(CACurrentMediaTime() - at).unwrap_or_default();
        let screen = (at > 0.0).then(|| Instant::now() - ago);
        let mut w = WATCH.lock().unwrap();
        if let Some(i) = w.frames.iter().position(|(i, ..)| *i == id) {
            let (_, times, presented) = w.frames.swap_remove(i);
            times.on_screen(presented, screen);
        } else if let Some(screen) = screen {
            // lumen's own screens: how smooth they move.
            let apart = w.before.map(|t| screen.saturating_duration_since(t));
            let apart = apart.unwrap_or_default().as_secs_f64() * 1000.0;
            tracing::debug!(apart, "picture on screen");
        }
        w.before = screen.or(w.before);
        w.frames.retain(|(i, ..)| *i > id);
        w.pacer.on_screen(id, screen);
    }
}
