//! Host discovery: find Hosts on the LAN (mDNS), on the tailnet (Tailscale peers) and at addresses the
//! person added, then keep the ones that answer `serverinfo`.
//!
//! mDNS alone is not enough: hosts reached over Tailscale never see the multicast, so every Tailscale peer is
//! also probed on the Host HTTP port. Each candidate address gets one short plain-HTTP `serverinfo` request;
//! the answers are merged by the Host's `uniqueid`, so a Host seen on the LAN and on the tailnet is one
//! [`DiscoveredHost`] with both addresses.
//!
//! Needs a rustls crypto provider installed, like every [`HostClient`].

use std::collections::{HashMap, HashSet};
use std::net::IpAddr;
use std::time::Duration;

use serde::Deserialize;
use tokio::task::JoinSet;

use crate::http::{HostClient, HostError, ServerInfo, UniqueId};

/// The Host's default HTTP port (Sunshine and Apollo).
pub const DEFAULT_HTTP_PORT: u16 = 47989;

/// How long one `serverinfo` probe may take.
pub const DEFAULT_PROBE_TIMEOUT: Duration = Duration::from_secs(2);

/// How long to listen for mDNS answers.
pub const DEFAULT_MDNS_WAIT: Duration = Duration::from_secs(2);

/// How long `tailscale status --json` or the LocalAPI may take.
pub const TAILSCALE_TIMEOUT: Duration = Duration::from_secs(3);

/// The mDNS service type Hosts announce.
pub const MDNS_SERVICE: &str = "_nvstream._tcp.local.";

/// The CLI inside the macOS Tailscale app. That app puts no `tailscale` on the PATH and has no LocalAPI socket.
pub const TAILSCALE_APP_CLI: &str = "/Applications/Tailscale.app/Contents/MacOS/Tailscale";

/// Where tailscaled listens for its LocalAPI: Linux, then the open-source macOS daemon. (Windows has a named
/// pipe instead, but its installer always brings the CLI; the macOS app has only [`TAILSCALE_APP_CLI`].)
pub const TAILSCALE_SOCKETS: [&str; 2] = ["/var/run/tailscale/tailscaled.sock", "/var/run/tailscaled.socket"];

/// Where a candidate address came from. Ordered by preference: a Host's addresses are listed in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Source {
    /// Added by the person.
    Manual,
    /// Announced on the LAN.
    Mdns,
    /// A Tailscale peer.
    Tailscale,
}

/// An address to probe.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    /// A name, IPv4 or IPv6 address (no brackets).
    pub address: String,
    /// The Host HTTP port.
    pub port: u16,
    pub source: Source,
    /// The name the source gave (mDNS instance or Tailscale host name), if any.
    pub label: Option<String>,
}

/// One address a Host answered on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostAddress {
    pub address: String,
    pub port: u16,
    pub source: Source,
    pub label: Option<String>,
}

/// A Host that answered `serverinfo`, with every address it answered on.
#[derive(Clone, Debug, PartialEq)]
pub struct DiscoveredHost {
    /// The Host's `uniqueid`, as the Host sent it.
    pub unique_id: String,
    /// The first answer (from the most preferred address).
    pub info: ServerInfo,
    /// Sorted by [`Source`], then as found.
    pub addresses: Vec<HostAddress>,
}

/// Where Tailscale peers come from.
#[derive(Clone, Debug, Default)]
pub enum TailscaleSource {
    /// Skip Tailscale.
    Off,
    /// `tailscale status --json` when the CLI exists, else the LocalAPI socket.
    #[default]
    Auto,
    /// A `tailscale status --json` document already read (tests, or an app that reads it its own way).
    StatusJson(String),
    /// Probe [`DiscoverConfig::tailnet_names`] at their MagicDNS names. For iOS and Android, where the
    /// Tailscale app gives no CLI or LocalAPI to list peers but its DNS still resolves a peer's name.
    /// A bare name may also resolve through the LAN's own DNS; such an answer is still marked Tailscale.
    MagicDns,
}

/// What to search.
#[derive(Clone, Debug)]
pub struct DiscoverConfig {
    /// Listen for mDNS for this long; `None` skips mDNS.
    pub mdns: Option<Duration>,
    pub tailscale: TailscaleSource,
    /// The port Tailscale peers are probed on.
    pub tailscale_port: u16,
    /// Addresses added by the person: `host`, `host:port`, `[v6]:port` or a bare IPv6 address.
    pub manual: Vec<String>,
    /// Host names (as the Host reports them) of Hosts the person saved or paired. When the tailnet's peers
    /// cannot be listed ([`TailscaleSource::MagicDns`], the default on iOS and Android), each is probed on
    /// `tailscale_port` at its MagicDNS name, so a Host paired at home is found again over Tailscale.
    pub tailnet_names: Vec<String>,
    pub probe_timeout: Duration,
}

impl Default for DiscoverConfig {
    fn default() -> Self {
        Self {
            mdns: Some(DEFAULT_MDNS_WAIT),
            tailscale: default_tailscale_source(),
            tailscale_port: DEFAULT_HTTP_PORT,
            manual: Vec::new(),
            tailnet_names: Vec::new(),
            probe_timeout: DEFAULT_PROBE_TIMEOUT,
        }
    }
}

/// `MagicDns` on iOS and Android (no tailscale CLI or LocalAPI there), else `Auto`.
fn default_tailscale_source() -> TailscaleSource {
    if cfg!(any(target_os = "ios", target_os = "android")) { TailscaleSource::MagicDns } else { TailscaleSource::Auto }
}

/// The MagicDNS label Tailscale gives a machine called `hostname`: its first DNS label, lowercased, with
/// anything but `a-z`, `0-9` and `-` turned into `-`, no `-` at either end, at most 63 bytes. `None` when
/// nothing is left. (Tailscale adds a `-1` suffix to a name already taken; that case is not guessed.)
pub fn magicdns_label(hostname: &str) -> Option<String> {
    let first = hostname.trim().split('.').next().unwrap_or_default();
    let label: String = first
        .chars()
        .map(|c| c.to_ascii_lowercase())
        .map(|c| if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' { c } else { '-' })
        .collect();
    let mut label = label.trim_matches('-').to_string();
    label.truncate(63);
    let label = label.trim_end_matches('-').to_string();
    (!label.is_empty()).then_some(label)
}

/// One Tailscale candidate per distinct MagicDNS label of `names` (see [`magicdns_label`]), in the order
/// given. The address is the bare label, which the tailnet's DNS search domain resolves to the peer.
pub fn magicdns_candidates(names: &[String], port: u16) -> Vec<Candidate> {
    let mut seen = HashSet::new();
    names
        .iter()
        .filter_map(|n| magicdns_label(n))
        .filter(|l| seen.insert(l.clone()))
        .map(|l| Candidate { address: l.clone(), port, source: Source::Tailscale, label: Some(l) })
        .collect()
}

#[derive(Debug, thiserror::Error)]
pub enum DiscoverError {
    #[error("bad tailscale status JSON: {0}")]
    TailscaleJson(String),
    #[error("tailscale status unavailable: {0}")]
    TailscaleUnavailable(String),
    #[error("bad address {0:?}")]
    Address(String),
}

/// Split a manually added address into host and port (default [`DEFAULT_HTTP_PORT`]).
pub fn parse_address(s: &str) -> Result<(String, u16), DiscoverError> {
    let bad = || DiscoverError::Address(s.to_string());
    let s = s.trim();
    if s.is_empty() {
        return Err(bad());
    }
    if let Some(rest) = s.strip_prefix('[') {
        let (host, after) = rest.split_once(']').ok_or_else(bad)?;
        host.parse::<std::net::Ipv6Addr>().map_err(|_| bad())?;
        let port = match after {
            "" => DEFAULT_HTTP_PORT,
            p => p.strip_prefix(':').and_then(|p| p.parse().ok()).filter(|&p| p != 0).ok_or_else(bad)?,
        };
        return Ok((host.to_string(), port));
    }
    if s.parse::<std::net::Ipv6Addr>().is_ok() {
        return Ok((s.to_string(), DEFAULT_HTTP_PORT));
    }
    match s.rsplit_once(':') {
        Some((host, port)) if !host.is_empty() && !host.contains(':') => {
            let port = port.parse().ok().filter(|&p| p != 0).ok_or_else(bad)?;
            Ok((host.to_string(), port))
        }
        Some(_) => Err(bad()),
        None => Ok((s.to_string(), DEFAULT_HTTP_PORT)),
    }
}

// The fields of `tailscale status --json` discovery reads; everything else is ignored.
#[derive(Deserialize)]
struct Status {
    #[serde(rename = "Peer", default)]
    peer: Option<HashMap<String, Peer>>,
}

#[derive(Deserialize)]
struct Peer {
    #[serde(rename = "HostName", default)]
    host_name: String,
    #[serde(rename = "DNSName", default)]
    dns_name: String,
    #[serde(rename = "TailscaleIPs", default)]
    ips: Vec<String>,
    #[serde(rename = "Online", default)]
    online: Option<bool>,
}

/// The Tailscale peers worth probing, from a `tailscale status --json` document (or the LocalAPI's
/// `/localapi/v0/status`, the same document). Skips this machine (`Self`) and peers reported offline; each
/// peer gives one candidate, at its Tailscale IPv4 address when it has one. Sorted by label.
pub fn tailscale_candidates(json: &str, port: u16) -> Result<Vec<Candidate>, DiscoverError> {
    let status: Status = serde_json::from_str(json).map_err(|e| DiscoverError::TailscaleJson(e.to_string()))?;
    let mut out: Vec<Candidate> = status
        .peer
        .unwrap_or_default()
        .into_values()
        .filter(|p| p.online != Some(false))
        .filter_map(|p| {
            let ips: Vec<IpAddr> = p.ips.iter().filter_map(|ip| ip.parse().ok()).collect();
            let ip = ips.iter().find(|ip| ip.is_ipv4()).or(ips.first())?;
            let label = if !p.host_name.is_empty() {
                Some(p.host_name)
            } else {
                p.dns_name.split('.').next().filter(|s| !s.is_empty()).map(str::to_string)
            };
            Some(Candidate { address: ip.to_string(), port, source: Source::Tailscale, label })
        })
        .collect();
    out.sort_by(|a, b| a.label.cmp(&b.label).then_with(|| a.address.cmp(&b.address)));
    Ok(out)
}

/// Read the tailnet's status: `tailscale status --json` when the CLI exists, else the LocalAPI socket.
pub async fn read_tailscale_status() -> Result<String, DiscoverError> {
    match tailscale_cli_status(tailscale_clis(std::env::consts::OS)).await {
        Ok(json) => Ok(json),
        Err(cli) => match tailscale_socket_status().await {
            Ok(json) => Ok(json),
            Err(sock) => Err(DiscoverError::TailscaleUnavailable(format!("CLI: {cli}; LocalAPI: {sock}"))),
        },
    }
}

/// Windows' process creation flag for "open no console window".
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// The tailscale CLIs to try on `os` (a [`std::env::consts::OS`] name), in order.
pub fn tailscale_clis(os: &str) -> &'static [&'static str] {
    if os == "macos" { &["tailscale", TAILSCALE_APP_CLI] } else { &["tailscale"] }
}

/// `tailscale status --json` from the first of `clis` that answers, else why each one did not.
pub async fn tailscale_cli_status(clis: &[&str]) -> Result<String, String> {
    let mut errors = Vec::new();
    for cli in clis {
        match run_tailscale_status(cli).await {
            Ok(json) => return Ok(json),
            Err(e) => errors.push(format!("{cli}: {e}")),
        }
    }
    Err(errors.join("; "))
}

async fn run_tailscale_status(cli: &str) -> Result<String, String> {
    let mut cli = tokio::process::Command::new(cli);
    // lumen has no console of its own on Windows, so the CLI would open a console window at every look.
    #[cfg(windows)]
    cli.creation_flags(CREATE_NO_WINDOW);
    let run = cli
        .args(["status", "--json"])
        // Started by anything but a shell, the macOS app's binary opens the app unless this is set.
        .env("TAILSCALE_BE_CLI", "1")
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .output();
    let out = tokio::time::timeout(TAILSCALE_TIMEOUT, run)
        .await
        .map_err(|_| "timed out".to_string())?
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!("exited with {}", out.status));
    }
    String::from_utf8(out.stdout).map_err(|e| e.to_string())
}

#[cfg(unix)]
async fn tailscale_socket_status() -> Result<String, String> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let talk = async {
        let mut sock = tokio::net::UnixStream::connect(TAILSCALE_SOCKETS[0]).await;
        if sock.is_err() {
            sock = tokio::net::UnixStream::connect(TAILSCALE_SOCKETS[1]).await;
        }
        let mut sock = sock?;
        // HTTP/1.0: the answer is the plain body up to the close, never chunked.
        sock.write_all(b"GET /localapi/v0/status HTTP/1.0\r\nHost: local-tailscaled.sock\r\n\r\n").await?;
        let mut buf = Vec::new();
        sock.read_to_end(&mut buf).await?;
        Ok::<_, std::io::Error>(buf)
    };
    let buf = tokio::time::timeout(TAILSCALE_TIMEOUT, talk)
        .await
        .map_err(|_| "timed out".to_string())?
        .map_err(|e| e.to_string())?;
    let text = String::from_utf8(buf).map_err(|e| e.to_string())?;
    let (head, body) = text.split_once("\r\n\r\n").ok_or("no HTTP answer")?;
    let status_line = head.lines().next().unwrap_or_default();
    if status_line.split_whitespace().nth(1) != Some("200") {
        return Err(format!("answered {status_line:?}"));
    }
    Ok(body.to_string())
}

#[cfg(not(unix))]
async fn tailscale_socket_status() -> Result<String, String> {
    Err("no LocalAPI socket on this platform".into())
}

/// Listen for `_nvstream._tcp` announcements for `wait`; one candidate per announced address. On iOS
/// through the system's Bonjour ([`crate::bonjour`]), elsewhere with mdns-sd.
pub async fn mdns_candidates(wait: Duration) -> Result<Vec<Candidate>, String> {
    #[cfg(target_os = "ios")]
    return crate::bonjour::bonjour_candidates(crate::bonjour::DnsSd, wait).await;
    #[cfg(not(target_os = "ios"))]
    return mdns_sd_candidates(wait).await;
}

#[cfg(not(target_os = "ios"))]
async fn mdns_sd_candidates(wait: Duration) -> Result<Vec<Candidate>, String> {
    tokio::task::spawn_blocking(move || {
        let daemon = mdns_sd::ServiceDaemon::new().map_err(|e| e.to_string())?;
        let events = daemon.browse(MDNS_SERVICE).map_err(|e| e.to_string())?;
        let deadline = std::time::Instant::now() + wait;
        let mut out = Vec::new();
        while let Some(left) = deadline.checked_duration_since(std::time::Instant::now()) {
            let Ok(event) = events.recv_timeout(left) else { break };
            if let mdns_sd::ServiceEvent::ServiceResolved(service) = event {
                let label = service.get_fullname().split('.').next().map(str::to_string);
                let mut addrs: Vec<IpAddr> = service.get_addresses().iter().map(|a| a.to_ip_addr()).collect();
                // IPv4 first: a link-local IPv6 address needs its scope, which a URL cannot carry here.
                addrs.sort_by_key(|a| !a.is_ipv4());
                for addr in addrs {
                    if matches!(addr, IpAddr::V6(v6) if v6.is_unicast_link_local()) {
                        continue;
                    }
                    out.push(Candidate {
                        address: addr.to_string(),
                        port: service.get_port(),
                        source: Source::Mdns,
                        label: label.clone(),
                    });
                }
            }
        }
        let _ = daemon.stop_browse(MDNS_SERVICE);
        let _ = daemon.shutdown();
        Ok(out)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// One plain-HTTP `serverinfo` request to `address:port`, given at most `timeout` from start to answer.
pub async fn probe(address: &str, port: u16, timeout: Duration) -> Result<ServerInfo, HostError> {
    let client = HostClient::new(address, port, UniqueId::random())?;
    // The outer timeout also bounds what reqwest's own timeout might not (name resolution).
    match tokio::time::timeout(timeout, client.get(false, "/serverinfo", &[], Some(timeout))).await {
        Ok(body) => ServerInfo::parse(&body?),
        Err(_) => Err(HostError::Timeout(timeout)),
    }
}

/// Probe every candidate at once and merge the answers by `uniqueid`. Candidates with the same address and
/// port are probed once (the most preferred source keeps it); those that do not answer in time are dropped.
/// Hosts are sorted by their best address's source, then by host name.
pub async fn probe_candidates(candidates: Vec<Candidate>, timeout: Duration) -> Vec<DiscoveredHost> {
    let mut candidates = candidates;
    candidates.sort_by_key(|c| c.source);
    let mut seen = HashSet::new();
    candidates.retain(|c| seen.insert((c.address.to_ascii_lowercase(), c.port)));

    let mut probes = JoinSet::new();
    for (i, c) in candidates.iter().enumerate() {
        let (address, port) = (c.address.clone(), c.port);
        probes.spawn(async move { (i, probe(&address, port, timeout).await) });
    }
    let mut answers: Vec<(usize, ServerInfo)> = Vec::new();
    while let Some(joined) = probes.join_next().await {
        match joined {
            Ok((i, Ok(info))) => answers.push((i, info)),
            Ok((i, Err(e))) => {
                tracing::debug!(source = ?candidates[i].source, error = %e, "discovery probe got no Host");
            }
            Err(e) => tracing::warn!(error = %e, "discovery probe task failed"),
        }
    }
    // In candidate order, so the first answer for a Host is from its most preferred address.
    answers.sort_by_key(|(i, _)| *i);

    let mut hosts: Vec<DiscoveredHost> = Vec::new();
    for (i, info) in answers {
        let c = &candidates[i];
        let address = HostAddress { address: c.address.clone(), port: c.port, source: c.source, label: c.label.clone() };
        let key = info.unique_id.trim();
        if key.is_empty() {
            // No uniqueid to merge by: keep it on its own.
            hosts.push(DiscoveredHost { unique_id: String::new(), info, addresses: vec![address] });
        } else if let Some(host) = hosts.iter_mut().find(|h| h.unique_id.eq_ignore_ascii_case(key)) {
            host.addresses.push(address);
        } else {
            hosts.push(DiscoveredHost { unique_id: key.to_string(), info, addresses: vec![address] });
        }
    }
    hosts.sort_by(|a, b| {
        a.addresses[0].source.cmp(&b.addresses[0].source).then_with(|| a.info.hostname.cmp(&b.info.hostname))
    });
    hosts
}

/// Gather candidates from every source in `config` and probe them. A source that fails (no Tailscale, no
/// multicast) is logged and skipped, as is a manual address that does not parse.
pub async fn discover(config: &DiscoverConfig) -> Vec<DiscoveredHost> {
    let mut candidates = Vec::new();
    for entry in &config.manual {
        match parse_address(entry) {
            Ok((address, port)) => candidates.push(Candidate { address, port, source: Source::Manual, label: None }),
            Err(e) => tracing::warn!(error = %e, "skipping manual Host address"),
        }
    }

    let mdns = async {
        match config.mdns {
            Some(wait) => mdns_candidates(wait).await.unwrap_or_else(|e| {
                tracing::debug!(error = %e, "mDNS unavailable");
                Vec::new()
            }),
            None => Vec::new(),
        }
    };
    let tailscale = async {
        let names = || magicdns_candidates(&config.tailnet_names, config.tailscale_port);
        let json = match &config.tailscale {
            TailscaleSource::Off => return Vec::new(),
            TailscaleSource::MagicDns => return names(),
            TailscaleSource::StatusJson(json) => Ok(json.clone()),
            TailscaleSource::Auto => read_tailscale_status().await,
        };
        match json.and_then(|j| tailscale_candidates(&j, config.tailscale_port)) {
            Ok(c) => c,
            Err(e) => {
                tracing::debug!(error = %e, "no Tailscale peers");
                Vec::new()
            }
        }
    };
    let (from_mdns, from_tailscale) = tokio::join!(mdns, tailscale);
    candidates.extend(from_mdns);
    candidates.extend(from_tailscale);
    probe_candidates(candidates, config.probe_timeout).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_addresses() {
        assert_eq!(parse_address("host.example").unwrap(), ("host.example".into(), DEFAULT_HTTP_PORT));
        assert_eq!(parse_address(" 10.0.0.2:48000 ").unwrap(), ("10.0.0.2".into(), 48000));
        assert_eq!(parse_address("fd00::1").unwrap(), ("fd00::1".into(), DEFAULT_HTTP_PORT));
        assert_eq!(parse_address("[fd00::1]:48000").unwrap(), ("fd00::1".into(), 48000));
        assert_eq!(parse_address("[fd00::1]").unwrap(), ("fd00::1".into(), DEFAULT_HTTP_PORT));
        for bad in ["", "host:", "host:0", "host:99999", "[fd00::1", "[nope]:1", "[fd00::1]x", ":47989"] {
            assert!(parse_address(bad).is_err(), "{bad:?} parsed");
        }
    }

    #[test]
    fn tailscale_status_without_peers() {
        assert!(tailscale_candidates(r#"{"Peer": null}"#, 1).unwrap().is_empty());
        assert!(tailscale_candidates("{}", 1).unwrap().is_empty());
        assert!(tailscale_candidates("not json", 1).is_err());
    }
}
