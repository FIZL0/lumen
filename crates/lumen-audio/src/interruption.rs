//! The system taking the audio output away for a while (iOS: Siri, a phone call), and giving it back.

use std::time::{Duration, Instant};

/// What the system says about its interruption of the app's sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interruption {
    /// The system has stopped the app's output.
    Began,
    /// The app may play again. `should_resume` is the system's hint that it is meant to.
    Ended { should_resume: bool },
}

/// No callback for this long means the device has stopped asking for samples.
pub const SILENT_AFTER: Duration = Duration::from_secs(1);

/// Tells from the count of device callbacks whether the output runs, for the log.
#[derive(Debug)]
pub struct Pulse {
    count: u64,
    changed: Instant,
    running: Option<bool>,
}

impl Pulse {
    pub fn new(now: Instant) -> Self {
        Pulse {
            count: 0,
            changed: now,
            running: None,
        }
    }

    /// Takes the count of callbacks so far; `Some` when the output has started or stopped running since the last call.
    pub fn check(&mut self, count: u64, now: Instant) -> Option<bool> {
        let running = if count != self.count {
            self.count = count;
            self.changed = now;
            true
        } else if now.duration_since(self.changed) >= SILENT_AFTER {
            false
        } else {
            return None;
        };
        (self.running.replace(running) != Some(running)).then_some(running)
    }
}
