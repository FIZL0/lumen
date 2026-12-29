//! Seeing that nothing lumen sends on the Control stream gets to the Host (B133).
//!
//! For some seconds after a Wi-Fi roam the Wi-Fi can hold what lumen sends while video and the Host's own packets
//! still arrive (B134), so hearing from the Host does not show it. Its acknowledgements do: the Client pings it every
//! 100 ms on a reliable channel, and a Host that gets those acknowledges each. The ENet crate does not say when an
//! acknowledgement came, so [`AckSocket`] looks at the datagrams on their way in.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use rusty_enet::{MTU_MAX, PacketReceived, Socket, SocketOptions};

/// No acknowledgement for this long (ten pings) is a gap in the link. A link that is only too slow loses a few in a
/// row too, but hardly ever this many.
pub const GAP: Duration = Duration::from_secs(1);

/// In an ENet header's first two bytes: two bytes of time follow.
const FLAG_SENT_TIME: u16 = 1 << 15;
const COMMAND_MASK: u8 = 0x0f;
const COMMAND_ACKNOWLEDGE: u8 = 1;

/// Whether an ENet datagram carries an acknowledgement. ENet puts those before all else in a datagram.
fn acknowledges(datagram: &[u8]) -> bool {
    let [a, b, ..] = *datagram else { return false };
    let header = if u16::from_be_bytes([a, b]) & FLAG_SENT_TIME != 0 { 4 } else { 2 };
    datagram.get(header).is_some_and(|command| command & COMMAND_MASK == COMMAND_ACKNOWLEDGE)
}

/// A socket for ENet that raises a flag when an acknowledgement comes in.
pub struct AckSocket<S> {
    socket: S,
    acknowledged: Arc<AtomicBool>,
}

impl<S> AckSocket<S> {
    /// The socket, and the flag it raises; whoever reads the flag lowers it.
    pub fn new(socket: S) -> (Self, Arc<AtomicBool>) {
        let acknowledged = Arc::new(AtomicBool::new(false));
        (AckSocket { socket, acknowledged: acknowledged.clone() }, acknowledged)
    }
}

impl<S: Socket> Socket for AckSocket<S> {
    type Address = S::Address;
    type Error = S::Error;

    fn init(&mut self, options: SocketOptions) -> Result<(), S::Error> {
        self.socket.init(options)
    }

    fn send(&mut self, address: S::Address, buffer: &[u8]) -> Result<usize, S::Error> {
        self.socket.send(address, buffer)
    }

    fn receive(&mut self, buffer: &mut [u8; MTU_MAX]) -> Result<Option<(S::Address, PacketReceived)>, S::Error> {
        let received = self.socket.receive(buffer)?;
        if let Some((_, PacketReceived::Complete(len))) = &received
            && acknowledges(&buffer[..*len])
        {
            self.acknowledged.store(true, Ordering::Relaxed);
        }
        Ok(received)
    }
}

/// Knows when the Host last left lumen's packets unacknowledged for [`GAP`] or more.
#[derive(Debug)]
pub struct AckWatch {
    last_ack: Instant,
    gap_ended: Option<Instant>,
}

impl AckWatch {
    pub fn new(now: Instant) -> Self {
        AckWatch { last_ack: now, gap_ended: None }
    }

    /// Call when an acknowledgement came.
    pub fn acknowledged(&mut self, now: Instant) {
        if now.saturating_duration_since(self.last_ack) >= GAP {
            self.gap_ended = Some(now);
        }
        self.last_ack = now;
    }

    /// The end of the last gap: `now` while it still lasts.
    pub fn last_gap(&self, now: Instant) -> Option<Instant> {
        if now.saturating_duration_since(self.last_ack) >= GAP { Some(now) } else { self.gap_ended }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_acknowledgement_is_known_with_and_without_the_time() {
        assert!(acknowledges(&[0x80, 0, 1, 2, 0x01, 0, 0, 1, 0, 1, 1, 2]));
        assert!(acknowledges(&[0, 0, 0x01, 0, 0, 1, 0, 1, 1, 2]));
        assert!(!acknowledges(&[0x80, 0, 1, 2, 0x85, 0xff, 0, 1]), "the Host's own ping");
        assert!(!acknowledges(&[0x80, 0, 1, 2]));
        assert!(!acknowledges(&[0x80]));
    }

    #[test]
    fn a_gap_is_known_while_it_lasts_and_after_it() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut watch = AckWatch::new(start);
        watch.acknowledged(at(900));
        assert_eq!(watch.last_gap(at(1800)), None, "two waits, each too short");
        assert_eq!(watch.last_gap(at(1900)), Some(at(1900)));
        watch.acknowledged(at(2100));
        watch.acknowledged(at(2200));
        assert_eq!(watch.last_gap(at(2300)), Some(at(2100)));
    }
}
