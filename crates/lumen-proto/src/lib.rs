//! GameStream/Moonlight protocol client: pairing, session setup, streams.
//!
//! * [`http`]: the Host's HTTP API (`serverinfo`, `applist`, `launch`, `resume`, `cancel`) and its XML replies.
//! * [`displays`]: the Host's display list, on Hosts that offer one (Foundation-Sunshine `/displays`).
//! * [`pair`]: pairing with a Host, then HTTPS pinned to the Host's certificate.
//! * [`discover`]: finding Hosts over mDNS, Tailscale peers and added addresses.
//! * [`bonjour`]: the LAN part of discovery on iOS, through the system's Bonjour (DNS-SD).
//! * [`video`], [`audio`]: the Stream's RTP video and audio, put back together into encoded frames.
//! * [`fec`]: the Host's Reed-Solomon FEC that both streams use.
//! * [`rtsp`], [`control`]: setting up a Stream over RTSP, then its ENet control stream.
//! * [`wake`]: waking an offline Host with a Wake-on-LAN magic packet (works on its LAN only).
//! * [`input`]: keyboard, text, mouse, scroll, touch and pen packets sent over the control stream.

pub mod ack_watch;
pub mod audio;
pub mod bonjour;
pub mod control;
pub mod discover;
pub mod displays;
pub mod fec;
pub mod http;
pub mod input;
pub mod link_gap;
pub mod link_watch;
pub mod media_socket;
pub mod pair;
pub mod pair_otp;
pub mod resend;
pub mod rtsp;
pub mod server_commands;
pub mod video;
pub mod wake;

pub use http::{HostClient, HostError, ServerInfo, UniqueId};
pub use pair::{PairError, Paired, cancel_pairing, pair};
pub use pair_otp::pair_otp;
