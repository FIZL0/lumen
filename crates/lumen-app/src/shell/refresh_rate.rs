//! Asks an iPhone for its screen's top refresh rate while something moves.
//!
//! An iPhone with a 120 Hz screen shows an app at 60 Hz unless its Info.plist has
//! `CADisableMinimumFrameDurationOnPhone`, and even then iOS picks the rate, mostly a low one. A `CADisplayLink`
//! with a frame rate range is how an app asks for more. lumen's runs only while a finger is down, a screen moves
//! or a Stream shows. It draws nothing itself, and is paused the rest of the time, so an idle screen costs
//! nothing. Each tick also says how long a refresh really takes (Low Power Mode and heat lower the rate), which
//! the Stream's [`Pacer`](super::pacing::Pacer) counts with. On other platforms this does nothing.

use std::collections::HashSet;

use winit::event::TouchPhase;

/// Whether the top rate is wanted now.
#[derive(Debug, Default)]
pub struct Wanted {
    fingers: HashSet<u64>,
    moving: bool,
    stream: bool,
}

impl Wanted {
    /// A finger touched the screen, moved or went.
    pub fn touch(&mut self, id: u64, phase: TouchPhase) {
        match phase {
            TouchPhase::Started | TouchPhase::Moved => self.fingers.insert(id),
            TouchPhase::Ended | TouchPhase::Cancelled => self.fingers.remove(&id),
        };
    }

    /// A picture was drawn. `moving`: the next one differs, as something on it moves. `stream`: it shows a Stream.
    pub fn drawn(&mut self, moving: bool, stream: bool) {
        self.moving = moving;
        self.stream = stream;
    }

    pub fn now(&self) -> bool {
        !self.fingers.is_empty() || self.moving || self.stream
    }
}

/// The window's request to the system, which is only told when it changes.
#[derive(Default)]
pub(super) struct RefreshRate {
    pub wanted: Wanted,
    link: platform::Link,
}

impl RefreshRate {
    /// Asks for the top rate, or stops asking, as [`Wanted`] now says.
    pub fn follow(&mut self, window: &winit::window::Window) {
        self.link.ask(self.wanted.now(), window);
    }
}

#[cfg(target_os = "ios")]
mod platform {
    use std::time::Duration;

    use objc2::rc::Retained;
    use objc2::runtime::NSObject;
    use objc2::{AllocAnyThread, define_class, msg_send, sel};
    use objc2_foundation::{NSRunLoop, NSRunLoopCommonModes};
    use objc2_quartz_core::{CADisplayLink, CAFrameRateRange};
    use winit::window::Window;

    define_class!(
        // SAFETY: NSObject asks nothing of its subclasses, and this one has no Drop.
        #[unsafe(super(NSObject))]
        #[name = "LumenRefreshTicks"]
        struct Ticks;

        impl Ticks {
            #[unsafe(method(tick:))]
            fn tick(&self, link: &CADisplayLink) {
                let every = link.targetTimestamp() - link.timestamp();
                if let Ok(every) = Duration::try_from_secs_f64(every) {
                    crate::shell::screen_time::refresh_every(every);
                }
            }
        }
    );

    /// The display link, made when the top rate is first wanted.
    #[derive(Default)]
    pub struct Link(Option<Retained<CADisplayLink>>);

    impl Link {
        pub fn ask(&mut self, wanted: bool, window: &Window) {
            if !wanted && self.0.is_none() {
                return;
            }
            let link = self.0.get_or_insert_with(|| start(window));
            if link.isPaused() == wanted {
                link.setPaused(!wanted);
                // Unasked, iOS keeps the app at 60 Hz (seen in B73): the last tick's time is no longer true.
                if !wanted {
                    crate::shell::screen_time::refresh_every(crate::shell::pacing::REFRESH);
                }
            }
        }
    }

    fn start(window: &Window) -> Retained<CADisplayLink> {
        // SAFETY: NSObject's init.
        let ticks: Retained<Ticks> = unsafe { msg_send![Ticks::alloc(), init] };
        // SAFETY: `tick:` is Ticks' method and takes the link.
        let link = unsafe { CADisplayLink::displayLinkWithTarget_selector(&ticks, sel!(tick:)) };
        let top = window
            .current_monitor()
            .and_then(|m| m.refresh_rate_millihertz())
            .map_or(60.0, |rate| rate as f32 / 1000.0);
        // Apple's range for 120 Hz: 80 at least, 120 best.
        link.setPreferredFrameRateRange(CAFrameRateRange::new(top * 2.0 / 3.0, top, top));
        // SAFETY: winit runs the app on the main thread, whose run loop this is.
        unsafe { link.addToRunLoop_forMode(&NSRunLoop::mainRunLoop(), NSRunLoopCommonModes) };
        tracing::debug!(top, "display link");
        link
    }

    impl Drop for Link {
        fn drop(&mut self) {
            if let Some(link) = &self.0 {
                link.invalidate();
            }
        }
    }
}

#[cfg(not(target_os = "ios"))]
mod platform {
    #[derive(Default)]
    pub struct Link;

    impl Link {
        pub fn ask(&mut self, _wanted: bool, _window: &winit::window::Window) {}
    }
}
