//! The Stream's session thread to the window: its events, and the newest decoded frame.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use lumen_decode::CpuFrame;
use winit::event_loop::EventLoopProxy;

use super::UserEvent;
use crate::frame_times::FrameTimes;
use crate::session::{SessionEvent, SessionSink};

/// The newest decoded frame, waiting for the next redraw.
#[derive(Default)]
pub(super) struct FrameSlot {
    /// With the generation of the Stream it is from: a late one of the Stream before must not show.
    pub(super) frame: Mutex<Option<(u64, CpuFrame, FrameTimes)>>,
    /// A [`UserEvent::Frame`] is on its way; no need for another.
    pub(super) signalled: AtomicBool,
    /// The times of the uploaded frame no redraw has presented yet, with when it was taken and uploaded.
    pub(super) unshown: Mutex<Option<(FrameTimes, Instant, Instant)>>,
}

pub(super) struct Sink {
    pub(super) generation: u64,
    pub(super) proxy: EventLoopProxy<UserEvent>,
    pub(super) slot: Arc<FrameSlot>,
}

impl SessionSink for Sink {
    fn event(&self, event: SessionEvent) {
        let _ = self
            .proxy
            .send_event(UserEvent::Session(self.generation, Box::new(event)));
    }

    fn frame(&self, frame: CpuFrame, times: FrameTimes) {
        let new = (self.generation, frame, times);
        let old = self.slot.frame.lock().unwrap().replace(new);
        if let Some((.., times)) = old {
            times.replaced();
        }
        if !self.slot.signalled.swap(true, Ordering::AcqRel) {
            let _ = self.proxy.send_event(UserEvent::Frame);
        }
    }

    fn decoded_by(&self, decoder: &'static str) {
        let _ = self
            .proxy
            .send_event(UserEvent::DecodedBy(self.generation, decoder));
    }
}
