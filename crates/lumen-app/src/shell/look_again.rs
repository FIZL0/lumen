//! Looking for Hosts again without a press of Look again: after a first look that came too early, and after a
//! Stream.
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
//!
//! And on every platform, after a Stream ended: with an error (B45) or because the person ended it (B95). The one look
//! at its end can find the Host off, as it froze, restarted or crashed on that end, and its row stayed Offline once it
//! was back. lumen now looks every [`LOOK_AGAIN_AFTER`] until that Host answers. No number of looks ends this: a
//! computer can take minutes to start. A Host that answers the look at the Stream's end gets no more looks.
//!
//! The same looks follow a Wake (T161): the person woke the Host to use it, and it answers only once it has started.
//! And a connect that failed before there was a Stream (B121): the row said online, and the Host may be off.

use std::time::Duration;

use lumen_proto::discover::DiscoveredHost;

use crate::session::AfterStream;

/// How many more looks follow a look that found no Host on the LAN, after launch (iOS).
pub(super) const LOOKS_WHILE_NONE_NEARBY: u8 = 6;
/// The wait before each of those looks.
pub const LOOK_AGAIN_AFTER: Duration = Duration::from_secs(5);

/// What to do once a look for Hosts, or the wait for the next one, has ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Next {
    /// Look again now.
    Now,
    /// Wait [`LOOK_AGAIN_AFTER`], then ask [`LookAgain::on_wait_ended`].
    Later,
    /// Nothing.
    Stop,
}

/// Whether to look for Hosts again, and when.
#[derive(Debug)]
pub struct LookAgain {
    after_this_look: bool,
    looks_left: u8,
    /// The `uniqueid`s of the Hosts whose Stream ended, whose connect failed or that were sent Wake, and that have not
    /// answered since.
    lost: Vec<String>,
    /// A wait for the next look runs: a look the person asks for meanwhile starts no second one.
    waiting: bool,
}

impl LookAgain {
    /// `while_none_nearby`: look a few more times after launch while no Host is found on the LAN (iOS).
    pub fn new(while_none_nearby: bool) -> Self {
        Self {
            after_this_look: false,
            looks_left: if while_none_nearby {
                LOOKS_WHILE_NONE_NEARBY
            } else {
                0
            },
            lost: Vec::new(),
            waiting: false,
        }
    }

    /// The Stream of the Host with this `uniqueid` ended, and `after` follows. Unless it starts again, look until that
    /// Host answers: with an error or without one, as a Host can go down on an end the person asked for.
    pub fn on_stream_end(&mut self, unique_id: &str, after: &AfterStream) {
        match after {
            AfterStream::Restart => {}
            AfterStream::End(_) => {
                self.stop_waiting_for(unique_id);
                self.lost.push(unique_id.to_string());
            }
        }
    }

    /// Wake was sent to the Host with this `uniqueid`: look until it answers. Says whether to start the wait for the
    /// next look, or whether one runs already.
    pub fn on_wake_sent(&mut self, unique_id: &str) -> Next {
        self.stop_waiting_for(unique_id);
        self.lost.push(unique_id.to_string());
        if self.waiting {
            return Next::Stop;
        }
        self.wait_for_lost()
    }

    /// The connect to the Host with this `uniqueid` failed: look now, and until it answers. A look that runs already may
    /// have asked the Host before it went off, so the new one follows its end.
    pub fn on_connect_failed(&mut self, unique_id: &str, searching: bool) -> Next {
        self.stop_waiting_for(unique_id);
        self.lost.push(unique_id.to_string());
        if searching {
            self.after_this_look = true;
            return Next::Stop;
        }
        Next::Now
    }

    /// The Host with this `uniqueid` answered, or the person forgot it.
    pub fn stop_waiting_for(&mut self, unique_id: &str) {
        self.lost.retain(|l| !l.eq_ignore_ascii_case(unique_id));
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

    /// A look ended and found these Hosts; `on_look_ended` comes next.
    pub fn on_found(&mut self, found: &[DiscoveredHost]) {
        // The answers may be from before a connect failed; the look that follows this one tells.
        if self.after_this_look {
            return;
        }
        for host in found {
            self.stop_waiting_for(&host.unique_id);
        }
    }

    /// A look ended, and found a Host on the LAN or not. Says whether to look again now, later or not at all.
    pub fn on_look_ended(&mut self, on_host_list: bool, found_nearby: bool) -> Next {
        let asked = std::mem::take(&mut self.after_this_look);
        if found_nearby {
            self.looks_left = 0;
        }
        if on_host_list && asked {
            return Next::Now;
        }
        if self.waiting {
            return Next::Stop;
        }
        if on_host_list && self.looks_left > 0 {
            self.looks_left -= 1;
            self.waiting = true;
        }
        self.wait_for_lost()
    }

    /// The wait after [`Next::Later`] is over.
    pub fn on_wait_ended(&mut self, on_host_list: bool, searching: bool) -> Next {
        self.waiting = false;
        if !on_host_list {
            // Pairing or a Stream: no look now, but go on once the person is back on the Host list.
            return self.wait_for_lost();
        }
        // The end of a look that still runs says what follows.
        if searching { Next::Stop } else { Next::Now }
    }

    fn wait_for_lost(&mut self) -> Next {
        self.waiting |= !self.lost.is_empty();
        if self.waiting {
            Next::Later
        } else {
            Next::Stop
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{AfterStream, LOOKS_WHILE_NONE_NEARBY, LookAgain, Next};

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
            assert_eq!(l.on_wait_ended(true, false), Next::Now);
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

    #[test]
    fn a_lost_host_is_looked_for_until_it_answers_however_long_that_takes() {
        let mut l = LookAgain::new(false);
        l.on_stream_end("ID-A", &AfterStream::End(None));
        for _ in 0..100 {
            assert_eq!(l.on_look_ended(true, true), Next::Later);
            assert_eq!(l.on_wait_ended(true, false), Next::Now);
        }
        l.stop_waiting_for("id-a");
        assert_eq!(l.on_look_ended(true, true), Next::Stop);
    }

    #[test]
    fn a_look_the_person_asks_for_starts_no_second_wait() {
        let mut l = LookAgain::new(false);
        l.on_stream_end("ID-A", &AfterStream::End(None));
        assert_eq!(l.on_look_ended(true, false), Next::Later);
        // Look again pressed during the wait: that look ends, and the one wait goes on.
        assert_eq!(l.on_look_ended(true, false), Next::Stop);
        // Pressed again, and still running when the wait ends: its end starts the next wait.
        assert_eq!(l.on_wait_ended(true, true), Next::Stop);
        assert_eq!(l.on_look_ended(true, false), Next::Later);
    }

    #[test]
    fn a_woken_host_is_looked_for_until_it_answers() {
        let mut l = LookAgain::new(false);
        assert_eq!(l.on_look_ended(true, false), Next::Stop);
        assert_eq!(l.on_wake_sent("ID-A"), Next::Later);
        for _ in 0..100 {
            assert_eq!(l.on_wait_ended(true, false), Next::Now);
            assert_eq!(l.on_look_ended(true, false), Next::Later);
        }
        l.stop_waiting_for("id-a");
        assert_eq!(l.on_wait_ended(true, false), Next::Now);
        assert_eq!(l.on_look_ended(true, false), Next::Stop);
    }

    #[test]
    fn wake_starts_no_second_wait() {
        let mut l = LookAgain::new(false);
        l.on_stream_end("ID-A", &AfterStream::End(None));
        assert_eq!(l.on_look_ended(true, false), Next::Later);
        assert_eq!(l.on_wake_sent("ID-A"), Next::Stop);
        assert_eq!(l.on_wake_sent("ID-B"), Next::Stop);
        // Answered once, neither is looked for again, however often Wake was pressed.
        l.stop_waiting_for("ID-A");
        l.stop_waiting_for("ID-B");
        assert_eq!(l.on_wait_ended(true, false), Next::Now);
        assert_eq!(l.on_look_ended(true, false), Next::Stop);
    }

    #[test]
    fn a_failed_connect_starts_no_second_wait() {
        let mut l = LookAgain::new(false);
        assert_eq!(l.on_connect_failed("ID-A", false), Next::Now);
        assert_eq!(l.on_look_ended(true, false), Next::Later);
        // Try Again during the wait fails too: it looks at once, and the one wait goes on.
        assert_eq!(l.on_connect_failed("ID-A", false), Next::Now);
        assert_eq!(l.on_look_ended(true, false), Next::Stop);
        l.stop_waiting_for("id-a");
        assert_eq!(l.on_wait_ended(true, false), Next::Now);
        assert_eq!(l.on_look_ended(true, false), Next::Stop);
    }

    #[test]
    fn off_the_host_list_the_looks_for_a_lost_host_pause() {
        let mut l = LookAgain::new(false);
        l.on_stream_end("ID-A", &AfterStream::End(None));
        assert_eq!(l.on_look_ended(false, false), Next::Later);
        assert_eq!(l.on_wait_ended(false, false), Next::Later);
        assert_eq!(l.on_wait_ended(true, false), Next::Now);
    }

    #[test]
    fn two_lost_hosts_are_both_looked_for() {
        let mut l = LookAgain::new(false);
        l.on_stream_end("ID-A", &AfterStream::End(None));
        l.on_stream_end("ID-B", &AfterStream::End(None));
        l.stop_waiting_for("ID-B");
        assert_eq!(l.on_look_ended(true, false), Next::Later);
        assert_eq!(l.on_wait_ended(true, false), Next::Now);
        l.stop_waiting_for("ID-A");
        assert_eq!(l.on_look_ended(true, false), Next::Stop);
    }
}
