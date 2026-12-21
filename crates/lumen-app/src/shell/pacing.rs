//! Drawing a Stream's frame when it arrives, without a queue of pictures waiting for the screen.
//!
//! On an iPhone winit delivers a redraw with the screen refresh, so a decoded frame waited for one refresh to be
//! drawn and for the next to be seen. There lumen draws a Stream's frame as soon as it arrives. The screen still
//! takes one picture per refresh: a second one drawn before it took the first would wait a refresh longer, and
//! every picture after it too. So while a picture waits for the screen no other is drawn: the redraw is held.
//!
//! A held redraw drawn as soon as the screen is free would keep that going: its picture waits for the whole next
//! refresh, the next frame arrives meanwhile and is held in turn, and so on for the rest of the Stream. So a held
//! redraw first gives the next frame [`GRACE`] to arrive and take its place.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Whether this platform draws a Stream's frame on arrival: only where the screen says when it took a picture.
pub const DRAW_ON_ARRIVAL: bool = cfg!(target_os = "ios");

/// A picture the screen has not taken after this long was dropped (the app left the front): do not wait for it.
pub const LOST: Duration = Duration::from_millis(100);

/// How long a held redraw waits for a newer frame once the screen is free: a little more than a frame at 60 fps.
pub const GRACE: Duration = Duration::from_millis(18);

/// The pictures on their way to the screen, and whether a redraw waits for them.
#[derive(Debug, Default)]
pub struct Pacer {
    waiting: VecDeque<(u64, Instant)>,
    next: u64,
    held: bool,
    /// When the screen became free for the held redraw.
    free: Option<Instant>,
}

impl Pacer {
    pub const fn new() -> Self {
        Pacer {
            waiting: VecDeque::new(),
            next: 0,
            held: false,
            free: None,
        }
    }

    /// A redraw of the Stream is wanted at `now`. True: draw. False: it is held until [`Pacer::on_screen`] or
    /// [`Pacer::retry_at`].
    pub fn ask(&mut self, now: Instant) -> bool {
        self.waiting
            .retain(|(_, since)| now.saturating_duration_since(*since) < LOST);
        self.held = !self.waiting.is_empty();
        self.free = None;
        !self.held
    }

    /// A picture is being drawn at `now`, for whatever reason: its number.
    pub fn drawn(&mut self, now: Instant) -> u64 {
        self.held = false;
        self.free = None;
        self.next += 1;
        self.waiting.push_back((self.next, now));
        self.next
    }

    /// The screen took picture `id`, or dropped it, at `now`. True when a redraw is held: look at
    /// [`Pacer::retry_at`] again.
    pub fn on_screen(&mut self, id: u64, now: Instant) -> bool {
        // The screen takes them in order: older ones are gone too.
        self.waiting.retain(|(i, _)| *i > id);
        if self.held && self.waiting.is_empty() && self.free.is_none() {
            self.free = Some(now);
            return true;
        }
        false
    }

    /// When to ask again for a held redraw: after the grace, or when the picture before it counts as lost.
    pub fn retry_at(&self) -> Option<Instant> {
        if !self.held {
            return None;
        }
        match (self.free, self.waiting.back()) {
            (Some(free), _) => Some(free + GRACE),
            (None, Some((_, since))) => Some(*since + LOST),
            (None, None) => None,
        }
    }
}
