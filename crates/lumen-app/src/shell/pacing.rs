//! Drawing a Stream's frame when it arrives, without a queue of pictures waiting for the screen.
//!
//! On an iPhone winit delivers a redraw with the screen refresh, so a decoded frame waited for one refresh to be
//! drawn. There lumen draws a Stream's frame as soon as it arrives. The screen still takes one picture per
//! refresh, and a second picture drawn for the same refresh goes to the next one. So would every picture after it,
//! each a refresh late behind the one before, for as long as the Stream sends a frame per refresh. So a frame
//! whose refresh is already taken is held: the next frame takes its place, or, when none comes, it is drawn just
//! in time for the refresh after.
//!
//! A redraw for lumen's own controls comes with the refresh, for one at each move of a finger. Drawn then, it would
//! take the refresh the next frame needs. So while frames are flowing it waits for that frame, which shows both.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Whether this platform draws a Stream's frame on arrival: only where the screen says when it took a picture.
/// The iOS Simulator's Metal does not say (it has no presented handler).
pub const DRAW_ON_ARRIVAL: bool = cfg!(all(target_os = "ios", not(target_abi = "sim")));

/// Between the screen's refreshes at 60 Hz, which counts until the screen says otherwise ([`Pacer::refresh_every`]).
pub const REFRESH: Duration = Duration::from_nanos(16_666_667);

/// Drawing a picture, with some room. Measured on an iPhone 15 Pro (B41): about 4 ms.
pub const DRAWING: Duration = Duration::from_nanos(5_333_333);

/// From the start of drawing a picture to the earliest refresh that can show it, on a screen with `refresh`
/// between its refreshes: iOS takes the finished picture one refresh before it is seen (B41).
pub const fn lead(refresh: Duration) -> Duration {
    refresh.saturating_add(DRAWING)
}

/// The refresh times a screen can have, 240 to 24 Hz. Anything else is no refresh time (the first tick after a
/// pause, say).
const REAL: std::ops::RangeInclusive<Duration> =
    Duration::from_micros(4_100)..=Duration::from_micros(41_700);

/// A frame this little too early for a free refresh is drawn all the same. Frames never come exactly one refresh
/// apart: while they arrive around the last moment for one, some are just early and the next just late, and the
/// late one leaves the refresh free that the early one takes.
pub const SLACK: Duration = Duration::from_millis(3);

/// At most this many frames in a row are drawn early by [`SLACK`]. More are no chance: every frame is then seen a
/// refresh later than it could be, until one is held and the next catches up.
pub const MOST_EARLY: u32 = 8;

/// Frames at most this far apart are flowing (30 fps and faster): the next one is due soon.
pub const FLOWING: Duration = Duration::from_millis(40);

/// A redraw waits this much longer than the last two frames were apart for a frame that is due.
pub const LATE: Duration = Duration::from_millis(8);

/// A held redraw is drawn this much before the last moment for its refresh: the timer may be late.
pub const MARGIN: Duration = Duration::from_millis(2);

/// A picture the screen has not taken after this long was dropped (the app left the front): do not wait for it.
pub const LOST: Duration = Duration::from_millis(100);

/// The pictures on their way to the screen, and whether a redraw waits for them.
#[derive(Debug)]
pub struct Pacer {
    /// Between the screen's refreshes now.
    refresh: Duration,
    /// Each picture's number and when its drawing began.
    waiting: VecDeque<(u64, Instant)>,
    /// The last picture's number.
    last: u64,
    /// When the screen took the newest picture it took so far.
    shown: Option<Instant>,
    /// When the last frame arrived.
    frame: Option<Instant>,
    /// How long after the one before it, when they are flowing.
    apart: Option<Duration>,
    /// Frames drawn too early for a free refresh, since the last that was not.
    early: u32,
    /// When the redraw being drawn was asked for.
    began: Option<Instant>,
    /// When to draw a held redraw.
    held: Option<Instant>,
}

impl Default for Pacer {
    fn default() -> Self {
        Self::new()
    }
}

impl Pacer {
    pub const fn new() -> Self {
        Pacer {
            refresh: REFRESH,
            waiting: VecDeque::new(),
            last: 0,
            shown: None,
            frame: None,
            apart: None,
            early: 0,
            began: None,
            held: None,
        }
    }

    /// The screen now has `refresh` between its refreshes.
    pub fn refresh_every(&mut self, refresh: Duration) {
        if REAL.contains(&refresh) {
            self.refresh = refresh;
        }
    }

    /// A frame arrived at `now`. True: draw it. False: it is held until [`Pacer::retry_at`], unless a newer one
    /// comes before.
    pub fn frame(&mut self, now: Instant) -> bool {
        self.apart = self
            .frame
            .replace(now)
            .map(|before| now.saturating_duration_since(before))
            .filter(|apart| *apart <= FLOWING);
        self.ask(now)
    }

    /// The system wants the Stream redrawn at `now`, maybe with no new frame. True: draw. False: it is held, as in
    /// [`Pacer::frame`].
    pub fn redraw(&mut self, now: Instant) -> bool {
        let due = self
            .frame
            .zip(self.apart)
            .map(|(t, apart)| t + apart + LATE);
        let Some(due) = due.filter(|due| now < *due) else {
            return self.ask(now);
        };
        self.held = Some(self.held.map_or(due, |held| held.min(due)));
        false
    }

    /// The held redraw's time came at `now`. True: draw. False: it is held again.
    pub fn ask(&mut self, now: Instant) -> bool {
        self.waiting
            .retain(|(_, drawn)| now.saturating_duration_since(*drawn) < LOST);
        let lead = lead(self.refresh);
        let taken = self.taken().filter(|taken| now + lead <= *taken);
        let slack = taken.is_some_and(|taken| now + lead + SLACK > taken);
        self.early = if slack { self.early + 1 } else { 0 };
        self.held = taken
            .filter(|_| !slack || self.early > MOST_EARLY)
            .map(|taken| taken + self.refresh - lead)
            // Held to catch up, it must not go just before the next frame, which comes at about this time.
            .map(|last_moment| {
                if slack {
                    last_moment + MARGIN
                } else {
                    last_moment - MARGIN
                }
            });
        if self.held.is_some() {
            self.early = 0;
        }
        self.began = self.held.is_none().then_some(now);
        self.began.is_some()
    }

    /// The screen's next drawable was taken at `now`, for a redraw asked for before or any other: its number.
    pub fn drawn(&mut self, now: Instant) -> u64 {
        self.held = None;
        self.last += 1;
        let began = self.began.take().unwrap_or(now);
        self.waiting.push_back((self.last, began));
        self.last
    }

    /// The screen showed picture `id` at `screen`, or dropped it (`None`).
    pub fn on_screen(&mut self, id: u64, screen: Option<Instant>) {
        // The screen takes them in order: older ones are gone too.
        self.waiting.retain(|(i, _)| *i > id);
        self.shown = screen.or(self.shown);
    }

    /// When to draw a held redraw that no newer frame has replaced: in time for the refresh after the taken one.
    pub fn retry_at(&self) -> Option<Instant> {
        self.held
    }

    /// The refresh the last picture on its way will be shown at: the first it can make after the picture before it.
    /// `None` when no picture is on its way, or none was shown yet.
    fn taken(&self) -> Option<Instant> {
        self.waiting.back()?;
        let mut at = self.shown?;
        for (_, drawn) in &self.waiting {
            at += self.refresh;
            let ready = *drawn + lead(self.refresh);
            if let Some(late) = ready.checked_duration_since(at) {
                at += self.refresh * late.as_nanos().div_ceil(self.refresh.as_nanos()) as u32;
            }
        }
        Some(at)
    }
}
