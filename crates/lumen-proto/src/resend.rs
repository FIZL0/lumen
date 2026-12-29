//! Sending what a short gap in the link lost again, as soon as the Host answers (B141).
//!
//! ENet sends a lost reliable packet again after a wait that doubles each time, so after a gap a key press can stay
//! unsent for about as long as the gap lasted, and all later ones on its channel wait behind it at the Host. ENet has
//! no setting for that wait, so [`ResendSocket`] sits between ENet and the real socket and keeps a copy of each
//! reliable command until the Host acknowledges it. An acknowledgement says when lumen sent what it is for. What
//! lumen sent well before that and the Host has not acknowledged is lost: it goes out again at once.
//!
//! The copies keep their ENet sequence numbers, so the Host still delivers each channel in order, and ignores
//! whatever it gets twice, also when ENet's own resend comes later.

use std::time::Instant;

use rusty_enet::{MTU_MAX, PacketReceived, Socket, SocketOptions};

/// A command sent this much earlier (ms) than one the Host acknowledged is lost. Shorter than the 100 ms between
/// two pings, so the first ping through after a gap shows the loss of all but what was sent just before it (the next
/// ping shows that); longer than packets overtake each other by.
const OVERTAKEN_MS: u16 = 50;

/// Copies go out in datagrams of up to this size, which fits every link lumen is used on (a tailnet carries 1280
/// bytes). A longer command goes alone, as ENet sent it.
const DATAGRAM_MAX: usize = 1200;

/// In an ENet header's first two bytes: two bytes of time follow.
const FLAG_SENT_TIME: u16 = 1 << 15;
/// In an ENet header's first two bytes: the commands are compressed. Neither lumen nor the Host does that.
const FLAG_COMPRESSED: u16 = 1 << 14;

const COMMAND_MASK: u8 = 0x0f;
const ACKNOWLEDGE: u8 = 1;
const SEND_RELIABLE: u8 = 6;
const SEND_FRAGMENT: u8 = 8;

fn be16(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(bytes.get(at..at + 2)?.try_into().unwrap()))
}

/// Splits an ENet datagram into the time in its header, if it has one, and its commands.
fn parse(datagram: &[u8]) -> (Option<u16>, Vec<&[u8]>) {
    let mut commands = Vec::new();
    let Some(head) = be16(datagram, 0).filter(|head| head & FLAG_COMPRESSED == 0) else { return (None, commands) };
    let (time, mut rest) = if head & FLAG_SENT_TIME != 0 {
        (be16(datagram, 2), datagram.get(4..).unwrap_or_default())
    } else {
        (None, &datagram[2..])
    };
    while let Some(first) = rest.first() {
        // The size of each command, and where the length of the data after it stands.
        let (size, data_length_at) = match first & COMMAND_MASK {
            ACKNOWLEDGE => (8, None),
            2 => (48, None), // connect
            3 => (44, None), // verify connect
            4 => (8, None),  // disconnect
            5 => (4, None),  // ENet's own ping
            SEND_RELIABLE => (6, Some(4)),
            7 | 9 => (8, Some(6)), // send unreliable, send unsequenced
            SEND_FRAGMENT | 12 => (24, Some(6)),
            10 => (12, None), // bandwidth limit
            11 => (16, None), // throttle configure
            _ => break,
        };
        let data = data_length_at.map_or(Some(0), |at| be16(rest, at));
        let Some((command, after)) = data.and_then(|data| rest.split_at_checked(size + usize::from(data))) else {
            break;
        };
        commands.push(command);
        rest = after;
    }
    (time, commands)
}

/// A reliable command the Host has not acknowledged yet.
struct Unacknowledged {
    channel: u8,
    sequence: u16,
    command: Vec<u8>,
    /// ENet's time (ms) when it was last sent.
    sent: u16,
}

/// A socket for ENet that sends what was lost again as soon as the Host's acknowledgements show it.
pub struct ResendSocket<S> {
    socket: S,
    /// In the order they were first sent.
    unacknowledged: Vec<Unacknowledged>,
    /// The first two bytes of ENet's last header with a time, that time, and when it was.
    header: Option<([u8; 2], u16, Instant)>,
}

impl<S: Socket> ResendSocket<S> {
    pub fn new(socket: S) -> Self {
        ResendSocket { socket, unacknowledged: Vec::new(), header: None }
    }

    /// Keep a copy of the reliable commands in a datagram ENet sends.
    fn sending(&mut self, datagram: &[u8]) {
        let (Some(sent), commands) = parse(datagram) else { return };
        self.header = Some(([datagram[0], datagram[1]], sent, Instant::now()));
        for command in commands {
            if !matches!(command[0] & COMMAND_MASK, SEND_RELIABLE | SEND_FRAGMENT) {
                continue;
            }
            let (channel, sequence) = (command[1], u16::from_be_bytes([command[2], command[3]]));
            match self.unacknowledged.iter_mut().find(|u| (u.channel, u.sequence) == (channel, sequence)) {
                Some(again) => again.sent = sent,
                None => {
                    self.unacknowledged.push(Unacknowledged { channel, sequence, command: command.to_vec(), sent });
                }
            }
        }
    }

    /// Take in the acknowledgements in a datagram from the Host, and send again what they show to be lost.
    fn received(&mut self, address: S::Address, datagram: &[u8]) {
        let mut acknowledged = Vec::new();
        for command in parse(datagram).1 {
            if command[0] & COMMAND_MASK == ACKNOWLEDGE {
                let sequence = u16::from_be_bytes([command[4], command[5]]);
                self.unacknowledged.retain(|u| (u.channel, u.sequence) != (command[1], sequence));
                acknowledged.push(u16::from_be_bytes([command[6], command[7]]));
            }
        }
        let Some((flags, time, at)) = self.header.filter(|_| !acknowledged.is_empty()) else { return };
        // The time ENet would write now: the Host sends it back, and ENet takes the round trip from it.
        let now = time.wrapping_add(at.elapsed().as_millis() as u16);
        let [high, low] = now.to_be_bytes();
        let header = [flags[0], flags[1], high, low];

        let mut out = header.to_vec();
        for lost in &mut self.unacknowledged {
            // ENet's time wraps around: half its range counts as earlier.
            let overtaken = |acknowledged: &u16| (OVERTAKEN_MS..0x8000).contains(&acknowledged.wrapping_sub(lost.sent));
            if !acknowledged.iter().any(overtaken) {
                continue;
            }
            if out.len() > header.len() && out.len() + lost.command.len() > DATAGRAM_MAX {
                // A copy that does not get out is no loss: ENet still sends the command again itself.
                let _ = self.socket.send(address.clone(), &out);
                out.truncate(header.len());
            }
            out.extend_from_slice(&lost.command);
            lost.sent = now;
        }
        if out.len() > header.len() {
            let _ = self.socket.send(address, &out);
        }
    }
}

impl<S: Socket> Socket for ResendSocket<S> {
    type Address = S::Address;
    type Error = S::Error;

    fn init(&mut self, options: SocketOptions) -> Result<(), S::Error> {
        self.socket.init(options)
    }

    fn send(&mut self, address: S::Address, buffer: &[u8]) -> Result<usize, S::Error> {
        // Also when the send fails: to ENet the commands are sent, and then lost.
        self.sending(buffer);
        self.socket.send(address, buffer)
    }

    fn receive(&mut self, buffer: &mut [u8; MTU_MAX]) -> Result<Option<(S::Address, PacketReceived)>, S::Error> {
        let received = self.socket.receive(buffer)?;
        if let Some((address, PacketReceived::Complete(len))) = &received {
            self.received(address.clone(), &buffer[..*len]);
        }
        Ok(received)
    }
}

#[cfg(test)]
mod tests {
    use std::net::SocketAddr;

    use super::*;

    /// Keeps what is sent; nothing ever comes in.
    #[derive(Default)]
    struct Wire(Vec<Vec<u8>>);

    impl Socket for Wire {
        type Address = SocketAddr;
        type Error = std::io::Error;

        fn send(&mut self, _: SocketAddr, buffer: &[u8]) -> std::io::Result<usize> {
            self.0.push(buffer.to_vec());
            Ok(buffer.len())
        }

        fn receive(&mut self, _: &mut [u8; MTU_MAX]) -> std::io::Result<Option<(SocketAddr, PacketReceived)>> {
            Ok(None)
        }
    }

    fn host() -> SocketAddr {
        "127.0.0.1:9".parse().unwrap()
    }

    fn reliable(channel: u8, sequence: u16, data: &[u8]) -> Vec<u8> {
        let mut c = vec![0x80 | SEND_RELIABLE, channel];
        c.extend_from_slice(&sequence.to_be_bytes());
        c.extend_from_slice(&(data.len() as u16).to_be_bytes());
        c.extend_from_slice(data);
        c
    }

    fn unsequenced(data: &[u8]) -> Vec<u8> {
        let mut c = vec![0x40 | 9, 3, 0, 0, 0, 1];
        c.extend_from_slice(&(data.len() as u16).to_be_bytes());
        c.extend_from_slice(data);
        c
    }

    fn acknowledge(channel: u8, sequence: u16, sent: u16) -> Vec<u8> {
        let mut c = vec![ACKNOWLEDGE, channel, 0, 0];
        c.extend_from_slice(&sequence.to_be_bytes());
        c.extend_from_slice(&sent.to_be_bytes());
        c
    }

    fn datagram(time: u16, commands: &[Vec<u8>]) -> Vec<u8> {
        let [high, low] = time.to_be_bytes();
        let mut d = vec![0x80, 7, high, low];
        d.extend(commands.concat());
        d
    }

    /// A socket that has sent these datagrams, with nothing on the wire since.
    fn sent(datagrams: &[Vec<u8>]) -> ResendSocket<Wire> {
        let mut socket = ResendSocket::new(Wire::default());
        for d in datagrams {
            socket.send(host(), d).unwrap();
        }
        socket.socket.0.clear();
        socket
    }

    #[test]
    fn what_a_later_acknowledgement_overtook_goes_out_again_once_and_in_order() {
        let (down, up) = (reliable(2, 5, b"down"), reliable(2, 6, b"up"));
        let mut socket = sent(&[
            datagram(1000, &[acknowledge(0, 1, 9), down.clone(), unsequenced(b"move")]),
            datagram(1500, std::slice::from_ref(&up)),
            datagram(2500, &[reliable(0, 40, b"ping")]),
        ]);
        socket.received(host(), &datagram(1, &[acknowledge(0, 40, 2500)]));
        assert_eq!(socket.socket.0.len(), 1);
        let again = &socket.socket.0[0];
        assert_eq!(again[..2], [0x80, 7]);
        let (time, commands) = parse(again);
        assert!((2500..3500).contains(&time.unwrap()), "a new time: {time:?}");
        assert_eq!(commands, [&down[..], &up[..]], "no acknowledgement and no old mouse move with them");

        socket.received(host(), &datagram(2, &[acknowledge(0, 40, 2500)]));
        assert_eq!(socket.socket.0.len(), 1, "sent again already");
    }

    #[test]
    fn what_is_acknowledged_or_only_just_sent_is_not_sent_again() {
        let mut socket = sent(&[
            datagram(1000, &[reliable(2, 5, b"down")]),
            datagram(1480, &[reliable(2, 6, b"up")]),
            datagram(1500, &[reliable(0, 40, b"ping")]),
        ]);
        socket.received(host(), &datagram(1, &[acknowledge(2, 5, 1000), acknowledge(0, 40, 1500)]));
        assert!(socket.socket.0.is_empty());
        assert_eq!(socket.unacknowledged.len(), 1);
    }

    #[test]
    fn a_loss_is_seen_when_enets_time_wraps_around() {
        let mut socket =
            sent(&[datagram(65_500, &[reliable(2, 5, b"down")]), datagram(100, &[reliable(0, 40, b"ping")])]);
        socket.received(host(), &datagram(1, &[acknowledge(0, 40, 100)]));
        assert_eq!(socket.socket.0.len(), 1);
    }

    #[test]
    fn many_lost_commands_go_out_in_datagrams_of_a_safe_size() {
        let lost: Vec<_> = (0..10).map(|i| datagram(1000, &[reliable(2, i, &[0; 500])])).collect();
        let mut socket = sent(&lost);
        socket.received(host(), &datagram(1, &[acknowledge(0, 40, 2000)]));
        assert_eq!(socket.socket.0.len(), 5);
        assert!(socket.socket.0.iter().all(|d| d.len() <= DATAGRAM_MAX));
    }

    #[test]
    fn damaged_datagrams_are_cut_where_they_stop_making_sense() {
        assert_eq!(parse(&[]).1.len(), 0);
        assert_eq!(parse(&[0x80, 7, 1]).1.len(), 0);
        assert_eq!(parse(&datagram(1, &[vec![0x0f, 0, 0, 0]])).1.len(), 0);
        let whole = datagram(1, &[acknowledge(0, 1, 1), reliable(2, 5, b"down")]);
        assert_eq!(parse(&whole).1.len(), 2);
        assert_eq!(parse(&whole[..whole.len() - 1]).1.len(), 1);
    }
}
