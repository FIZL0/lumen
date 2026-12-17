//! Looking for Hosts again after a first look that came too early.
//!
//! On iOS the first Bonjour browse asks for the Local Network permission. That first look for Hosts runs while
//! the prompt is still up, so it finds nothing on the LAN, and before this nothing looked again after the person
//! tapped Allow: Found nearby stayed empty until they tapped Look again (B31). Moonlight browses again every 5 s,
//! so it shows the Hosts. lumen now looks again in two cases:
//!
//! - when it is in the front again: the prompt takes it out of the front, and winit calls `resumed` again (iOS's
//!   "did become active") when the prompt closes, as it does when the person comes back from another app;
//! - on iOS, a few more times after launch while no Host was found on the LAN, in case the prompt closes
//!   without that call.

use std::time::Duration;

/// How many more looks follow a look that found no Host on the LAN, after launch (iOS).
pub(super) const LOOKS_WHILE_NONE_NEARBY: u8 = 6;
/// The wait before each of those looks.
pub(super) const LOOK_AGAIN_AFTER: Duration = Duration::from_secs(5);

/// What to do once a look for Hosts has ended.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Next {
    /// Look again now (one was asked for while this one ran).
    Now,
    /// Look again after [`LOOK_AGAIN_AFTER`].
    Later,
    /// Nothing.
    Stop,
}

/// Whether to look for Hosts again, and when.
#[derive(Debug)]
pub(super) struct LookAgain {
    after_this_look: bool,
    looks_left: u8,
}

impl LookAgain {
    /// `while_none_nearby`: look a few more times after launch while no Host is found on the LAN (iOS).
    pub(super) fn new(while_none_nearby: bool) -> Self {
        Self {
            after_this_look: false,
            looks_left: if while_none_nearby {
                LOOKS_WHILE_NONE_NEARBY
            } else {
                0
            },
        }
    }

    /// The app is in the front again. True when lumen should look for Hosts now. While a look is still running
    /// (it may have started before the permission was given), the new one waits for it to end, so an empty
    /// answer from the earlier look cannot replace the later one.
    pub(super) fn on_return(&mut self, on_host_list: bool, searching: bool) -> bool {
        if !on_host_list {
            return false;
        }
        if searching {
            self.after_this_look = true;
            return false;
        }
        true
    }

    /// A look ended, and found a Host on the LAN or not. Says whether to look again now, later or not at all.
    pub(super) fn on_look_ended(&mut self, on_host_list: bool, found_nearby: bool) -> Next {
        let asked = std::mem::take(&mut self.after_this_look);
        if found_nearby {
            self.looks_left = 0;
        }
        if !on_host_list {
            return Next::Stop;
        }
        if asked {
            return Next::Now;
        }
        if self.looks_left > 0 {
            self.looks_left -= 1;
            return Next::Later;
        }
        Next::Stop
    }
}

#[cfg(test)]
mod tests {
    use super::{LOOKS_WHILE_NONE_NEARBY, LookAgain, Next};

    #[test]
    fn back_on_the_host_list_looks_again() {
        let mut l = LookAgain::new(false);
        assert!(l.on_return(true, false));
        assert_eq!(l.on_look_ended(true, false), Next::Stop);
    }

    #[test]
    fn back_during_a_stream_or_pairing_does_not_look() {
        let mut l = LookAgain::new(false);
        assert!(!l.on_return(false, false));
        assert!(!l.on_return(false, true));
        assert_eq!(l.on_look_ended(true, false), Next::Stop);
    }

    #[test]
    fn back_while_a_look_runs_looks_again_once_it_ends() {
        // The first launch: the look starts with the permission prompt up, and the prompt closes before it ends.
        let mut l = LookAgain::new(false);
        assert!(!l.on_return(true, true));
        assert_eq!(l.on_look_ended(true, false), Next::Now);
        assert_eq!(
            l.on_look_ended(true, false),
            Next::Stop,
            "only one look again"
        );
    }

    #[test]
    fn a_look_asked_for_is_dropped_once_the_host_list_is_gone() {
        let mut l = LookAgain::new(false);
        assert!(!l.on_return(true, true));
        assert_eq!(l.on_look_ended(false, false), Next::Stop);
        assert_eq!(l.on_look_ended(true, false), Next::Stop);
    }

    #[test]
    fn none_nearby_after_launch_looks_again_a_few_times() {
        let mut l = LookAgain::new(true);
        for _ in 0..LOOKS_WHILE_NONE_NEARBY {
            assert_eq!(l.on_look_ended(true, false), Next::Later);
        }
        assert_eq!(
            l.on_look_ended(true, false),
            Next::Stop,
            "a bounded number of looks"
        );
    }

    #[test]
    fn a_host_found_nearby_ends_the_extra_looks() {
        let mut l = LookAgain::new(true);
        assert_eq!(l.on_look_ended(true, false), Next::Later);
        assert_eq!(l.on_look_ended(true, true), Next::Stop);
        assert_eq!(l.on_look_ended(true, false), Next::Stop);
    }

    #[test]
    fn off_ios_no_extra_looks() {
        let mut l = LookAgain::new(false);
        assert_eq!(l.on_look_ended(true, false), Next::Stop);
    }
}
