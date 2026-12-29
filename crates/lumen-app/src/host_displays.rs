//! The Host's displays for the next display Key combo, remembered over a Stream. Foundation-Sunshine leaves the
//! display it streams out of `/displays`, so one answer never shows them all: [`HostDisplays`] puts the list asked
//! for before the Stream and the ones asked for during it together, in the Host's order.

use lumen_proto::displays::HostDisplay;

/// The displays of one Host, and which one the Stream shows.
#[derive(Clone, Debug, Default)]
pub struct HostDisplays {
    /// Every display known, in the Host's order.
    known: Vec<HostDisplay>,
    /// The id of the display picked last; `None` while the Host streams the one it chose.
    current: Option<String>,
    /// The id of the display streamed before `current`.
    left: Option<String>,
    /// The Host was seen to leave the streamed display out of its list.
    hides_streamed: bool,
}

impl HostDisplays {
    /// The display to ask the Host for; `None` leaves it to the Host.
    pub fn current(&self) -> Option<&str> {
        self.current.as_deref()
    }

    /// Takes the list the Host gave before the Stream started. Once a display was picked, what is known is newer.
    pub fn listed_before_stream(&mut self, displays: &[HostDisplay]) {
        if self.current.is_none() {
            self.known = displays.to_vec();
        }
    }

    /// Moves on to the display after the current one, wrapping, given the list the Host gives during the Stream.
    /// `None` when there is nothing to switch to.
    pub fn next(&mut self, listed: &[HostDisplay]) -> Option<HostDisplay> {
        let current = self.current.clone().or_else(|| self.chosen_by_host(listed));
        let is_listed = |id: &str| listed.iter().any(|d| d.id == id);
        // Foundation-Sunshine gives the same answer for 3 s: with the current display in it, it is from before the
        // last switch, and lacks the display streamed then.
        let hidden = match &current {
            Some(id) if !is_listed(id) => {
                self.hides_streamed = true;
                current.as_deref()
            }
            Some(_) if self.hides_streamed => self.left.as_deref().filter(|id| !is_listed(id)),
            _ => None,
        };
        let displays = with_hidden(listed, hidden, &self.known);
        let next = match current.as_deref().and_then(|id| place(&displays, id)) {
            Some(_) if displays.len() < 2 => None,
            Some(at) => Some(displays[(at + 1) % displays.len()].clone()),
            // The current display is not known at all: start at the top.
            None => displays.first().cloned(),
        };
        self.known = displays;
        if let Some(next) = &next {
            self.left = current;
            self.current = Some(next.id.clone());
        }
        next
    }

    /// The display the Host streams when none was picked: the one that went missing from its list as the Stream
    /// started, else its primary.
    fn chosen_by_host(&self, listed: &[HostDisplay]) -> Option<String> {
        let mut missing = self.known.iter().filter(|d| place(listed, &d.id).is_none());
        let first_missing = missing.next();
        first_missing
            .filter(|d| d.primary)
            .or_else(|| missing.find(|d| d.primary))
            .or(first_missing)
            .or_else(|| listed.iter().find(|d| d.primary))
            // Several displays and none marked primary: take the first as the one the Host streams.
            .or_else(|| listed.first().filter(|_| listed.len() > 1))
            .map(|d| d.id.clone())
    }
}

fn place(displays: &[HostDisplay], id: &str) -> Option<usize> {
    displays.iter().position(|d| d.id == id)
}

/// `listed` with the display `hidden` put back where `known` has it: after the nearest one before it that is still
/// listed, else at the top.
fn with_hidden(
    listed: &[HostDisplay],
    hidden: Option<&str>,
    known: &[HostDisplay],
) -> Vec<HostDisplay> {
    let mut displays = listed.to_vec();
    if let Some(at) = hidden.and_then(|id| place(known, id)) {
        let before = known[..at].iter().rev().find_map(|d| place(listed, &d.id));
        displays.insert(before.map_or(0, |i| i + 1), known[at].clone());
    }
    displays
}
