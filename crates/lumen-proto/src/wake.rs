//! Wake: waking an offline Host with a Wake-on-LAN magic packet sent to its saved MAC address.
//!
//! The magic packet is six `0xFF` bytes, then the Host's MAC sixteen times (102 bytes), in a UDP datagram.
//! It is sent to the limited broadcast address and to every address the Host was last known by, on the
//! usual Wake-on-LAN ports and on the Host's stream ports (some Hosts' firewalls only let those through).
//! A broadcast does not cross a router or a Tailscale tunnel, so Wake works on the Host's LAN only.
//!
//! The Host gives its MAC in `serverinfo` over HTTPS only ([`crate::ServerInfo::mac`]), so the client
//! saves it while the Host is online and paired.

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::str::FromStr;

/// The Host's default HTTP port, from which its other ports are offset.
pub const DEFAULT_HTTP_PORT: u16 = 47989;

/// Ports sent to as they are: 9 is the standard Wake-on-LAN port; 47009 is the one Moonlight's Internet
/// Hosting Tool opens for Wake.
pub const FIXED_WAKE_PORTS: [u16; 2] = [9, 47009];

/// The Host's stream ports at the default HTTP port; for a Host on another HTTP port they move with it.
pub const STREAM_WAKE_PORTS: [u16; 5] = [47998, 47999, 48000, 48002, 48010];

/// Length of a magic packet: 6 bytes of `0xFF`, then 16 copies of the 6-byte MAC.
pub const MAGIC_PACKET_LEN: usize = 102;

/// A 6-byte Ethernet MAC address.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct MacAddress(pub [u8; 6]);

/// Why a MAC address string did not parse.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("not a MAC address: {0:?}")]
pub struct BadMac(pub String);

impl FromStr for MacAddress {
    type Err = BadMac;

    /// Reads `16:00:18:77:44:06`, `16-00-18-77-44-06` or `160018774406` (either case).
    fn from_str(s: &str) -> Result<Self, BadMac> {
        let bad = || BadMac(s.to_owned());
        let t = s.trim();
        let digits: String = if t.contains([':', '-']) {
            let parts: Vec<&str> = t.split([':', '-']).collect();
            if parts.len() != 6 || parts.iter().any(|p| p.len() != 2) {
                return Err(bad());
            }
            parts.concat()
        } else {
            t.to_owned()
        };
        if digits.len() != 12 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(bad());
        }
        let mut mac = [0u8; 6];
        for (i, byte) in mac.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&digits[2 * i..2 * i + 2], 16).map_err(|_| bad())?;
        }
        if mac == [0; 6] {
            // The Host reports all zeroes when it has no MAC to give.
            return Err(bad());
        }
        Ok(MacAddress(mac))
    }
}

impl fmt::Display for MacAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let m = self.0;
        write!(
            f,
            "{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}",
            m[0], m[1], m[2], m[3], m[4], m[5]
        )
    }
}

impl fmt::Debug for MacAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "MacAddress({self})")
    }
}

/// The magic packet that wakes the machine with this MAC.
pub fn magic_packet(mac: MacAddress) -> [u8; MAGIC_PACKET_LEN] {
    let mut packet = [0xFF; MAGIC_PACKET_LEN];
    for copy in packet[6..].as_chunks_mut::<6>().0 {
        *copy = mac.0;
    }
    packet
}

/// Where to send the magic packet, given the addresses the Host was known by (each with its HTTP port).
///
/// Each known address gets the fixed ports and its own stream ports. The limited broadcast address
/// (255.255.255.255) gets the fixed ports and the stream ports of every HTTP port seen (the default one
/// when none is known). No target is listed twice.
pub fn wake_targets(known: &[SocketAddr]) -> Vec<SocketAddr> {
    let mut targets: Vec<SocketAddr> = Vec::new();
    let mut push = |addr: SocketAddr| {
        if !targets.contains(&addr) {
            targets.push(addr);
        }
    };
    let mut http_ports: Vec<u16> = Vec::new();
    for addr in known {
        let http = if addr.port() == 0 {
            DEFAULT_HTTP_PORT
        } else {
            addr.port()
        };
        if !http_ports.contains(&http) {
            http_ports.push(http);
        }
        for port in FIXED_WAKE_PORTS {
            push(SocketAddr::new(addr.ip(), port));
        }
        for port in stream_ports(http) {
            push(SocketAddr::new(addr.ip(), port));
        }
    }
    if http_ports.is_empty() {
        http_ports.push(DEFAULT_HTTP_PORT);
    }
    let broadcast = IpAddr::V4(Ipv4Addr::BROADCAST);
    for port in FIXED_WAKE_PORTS {
        push(SocketAddr::new(broadcast, port));
    }
    for http in http_ports {
        for port in stream_ports(http) {
            push(SocketAddr::new(broadcast, port));
        }
    }
    targets
}

/// The stream ports for a Host on this HTTP port (skipping any that would fall outside 1..=65535).
fn stream_ports(http_port: u16) -> impl Iterator<Item = u16> {
    STREAM_WAKE_PORTS.into_iter().filter_map(move |p| {
        let port = i32::from(p) - i32::from(DEFAULT_HTTP_PORT) + i32::from(http_port);
        u16::try_from(port).ok().filter(|&p| p != 0)
    })
}

/// Why Wake sent nothing.
#[derive(Debug, thiserror::Error)]
pub enum WakeError {
    /// No UDP socket could be opened.
    #[error("could not open a UDP socket: {0}")]
    Socket(#[source] std::io::Error),
    /// Every send failed; the last error is kept.
    #[error("no magic packet could be sent: {0}")]
    NotSent(#[source] std::io::Error),
}

/// Sends the magic packet for `mac` to every target of [`wake_targets`]. Returns how many sends went out.
///
/// A send that went out does not mean the Host woke: the client sees that only when the Host answers again.
pub async fn wake(mac: MacAddress, known: &[SocketAddr]) -> Result<usize, WakeError> {
    wake_to(mac, &wake_targets(known)).await
}

/// Sends the magic packet for `mac` to exactly these targets. Returns how many sends went out.
pub async fn wake_to(mac: MacAddress, targets: &[SocketAddr]) -> Result<usize, WakeError> {
    let packet = magic_packet(mac);
    let v4 = open_socket("0.0.0.0:0").await?;
    // IPv6 has no broadcast; a known IPv6 address is sent to directly, when this machine has IPv6.
    let v6 = if targets.iter().any(SocketAddr::is_ipv6) {
        open_socket("[::]:0").await.ok()
    } else {
        None
    };
    let mut sent = 0;
    let mut last_err = None;
    for target in targets {
        let socket = match (target.is_ipv4(), &v6) {
            (true, _) => &v4,
            (false, Some(s)) => s,
            (false, None) => continue,
        };
        match socket.send_to(&packet, target).await {
            Ok(_) => {
                tracing::debug!(%target, "Wake: magic packet sent");
                sent += 1;
            }
            Err(e) => {
                tracing::debug!(%target, error = %e, "Wake: send failed");
                last_err = Some(e);
            }
        }
    }
    if sent == 0 {
        return Err(WakeError::NotSent(last_err.unwrap_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::AddrNotAvailable,
                "no address to send to",
            )
        })));
    }
    tracing::info!(sent, "Wake: magic packets sent");
    Ok(sent)
}

async fn open_socket(bind: &str) -> Result<tokio::net::UdpSocket, WakeError> {
    let socket = tokio::net::UdpSocket::bind(bind)
        .await
        .map_err(WakeError::Socket)?;
    socket.set_broadcast(true).map_err(WakeError::Socket)?;
    Ok(socket)
}
