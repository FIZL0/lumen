//! What the audio output does with the errors its device reports: log a few of them, and say when
//! they show the device stream is stuck and must be reopened.
//!
//! Some backends do not recover by themselves: cpal's ALSA loop (PipeWire on Linux) reports
//! "`alsa::poll()` returned POLLERR" tens of thousands of times a second after an underrun and
//! never plays again. [`ErrorGate`] turns that flood into one log line every [`LOG_EVERY`] and one
//! request to reopen. It has no device in it, so it is tested offline.

use std::time::{Duration, Instant};

/// At most one log line per this long; the errors in between are counted in the next line.
pub const LOG_EVERY: Duration = Duration::from_secs(5);
/// This many errors within [`STUCK_WINDOW`] mean the device stream is stuck. Underruns do not
/// count: the backend recovers from those by itself.
pub const STUCK_ERRORS: u32 = 8;
/// See [`STUCK_ERRORS`].
pub const STUCK_WINDOW: Duration = Duration::from_secs(1);

/// The kind of a device error, as far as recovery cares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    /// The device ran out of samples; the backend recovers by itself.
    Underrun,
    /// Anything else the backend reports.
    Other,
}

/// What to do about one error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Action {
    /// Log this error now; the number is how many errors were not logged since the last line.
    pub log: Option<u64>,
    /// Reopen the device stream. Asked once until [`ErrorGate::reopened`] is called.
    pub reopen: bool,
}

/// Rate-limits the error log and decides when to reopen the device stream.
#[derive(Debug, Default)]
pub struct ErrorGate {
    last_log: Option<Instant>,
    unlogged: u64,
    window_start: Option<Instant>,
    in_window: u32,
    reopen_asked: bool,
}

impl ErrorGate {
    /// A gate that has seen no error yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes one error seen at `now`.
    pub fn on_error(&mut self, kind: ErrorKind, now: Instant) -> Action {
        let log = match self.last_log {
            Some(at) if now.duration_since(at) < LOG_EVERY => {
                self.unlogged += 1;
                None
            }
            _ => {
                self.last_log = Some(now);
                Some(std::mem::take(&mut self.unlogged))
            }
        };

        if kind == ErrorKind::Underrun {
            return Action { log, reopen: false };
        }
        match self.window_start {
            Some(start) if now.duration_since(start) < STUCK_WINDOW => self.in_window += 1,
            _ => {
                self.window_start = Some(now);
                self.in_window = 1;
            }
        }
        let reopen = self.in_window >= STUCK_ERRORS && !self.reopen_asked;
        if reopen {
            self.reopen_asked = true;
        }
        Action { log, reopen }
    }

    /// The device stream was reopened: errors from now on count afresh towards the next reopen.
    /// The log limit carries on, so a stream that keeps breaking still logs one line per
    /// [`LOG_EVERY`].
    pub fn reopened(&mut self) {
        self.reopen_asked = false;
        self.window_start = None;
        self.in_window = 0;
    }

    /// Whether a reopen was asked and has not happened yet.
    pub fn reopen_pending(&self) -> bool {
        self.reopen_asked
    }
}
