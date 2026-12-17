//! Looking for Hosts again when lumen comes back to the front.
//!
//! On iOS the first Bonjour browse asks for the Local Network permission. That first look for Hosts runs while
//! the prompt is still up, so it finds nothing on the LAN, and before this nothing looked again after the person
//! tapped Allow: Found nearby stayed empty until they tapped Look again (B31). Moonlight browses all the time, so
//! it shows the Hosts. The prompt takes lumen out of the front, and winit calls `resumed` again (iOS's
//! "did become active") when it closes, as it does when the person comes back from another app. Then lumen
//! looks again, if the Host list is showing.

/// Whether to look for Hosts when the app is in the front again, and a look asked for while one was running.
#[derive(Debug, Default)]
pub(super) struct LookAgain {
    after_this_look: bool,
}

impl LookAgain {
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

    /// A look ended. True when a look was asked for while it ran: start that one now.
    pub(super) fn on_look_ended(&mut self) -> bool {
        std::mem::take(&mut self.after_this_look)
    }
}

#[cfg(test)]
mod tests {
    use super::LookAgain;

    #[test]
    fn back_on_the_host_list_looks_again() {
        let mut l = LookAgain::default();
        assert!(l.on_return(true, false));
        assert!(!l.on_look_ended(), "no look waits");
    }

    #[test]
    fn back_during_a_stream_or_pairing_does_not_look() {
        let mut l = LookAgain::default();
        assert!(!l.on_return(false, false));
        assert!(!l.on_return(false, true));
        assert!(!l.on_look_ended());
    }

    #[test]
    fn back_while_a_look_runs_looks_again_once_it_ends() {
        // The first launch: the look starts with the permission prompt up, and the prompt closes before it ends.
        let mut l = LookAgain::default();
        assert!(!l.on_return(true, true));
        assert!(l.on_look_ended());
        assert!(!l.on_look_ended(), "only one look again");
    }
}
