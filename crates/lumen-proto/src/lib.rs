//! GameStream/Moonlight protocol client: pairing, session setup, streams.
//!
//! * [`http`]: the Host's HTTP API (`serverinfo`, `applist`, `launch`, `resume`, `cancel`) and its XML replies.
//! * [`pair`]: pairing with a Host, then HTTPS pinned to the Host's certificate.
//! * [`discover`]: finding Hosts over mDNS, Tailscale peers and added addresses.

pub mod discover;
pub mod http;
pub mod pair;

pub use http::{HostClient, HostError, ServerInfo, UniqueId};
pub use pair::{PairError, Paired, cancel_pairing, pair};
