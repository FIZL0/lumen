//! The Host list and the steps before a Stream: discovery, pairing and a pinned HTTPS client.

use std::net::IpAddr;

use lumen_proto::discover::{self, DiscoverConfig, DiscoveredHost, Source, TailscaleSource};
use lumen_proto::http::App;
use lumen_proto::wake::MacAddress;
use lumen_proto::{HostClient, HostError, ServerInfo, UniqueId};
use rand_core::{OsRng, RngCore};

use crate::config::{AppConfig, ConfigStore, SavedHost};
use crate::failed_connect::UnseenApp;
use crate::frozen_host::FrozeBefore;
use crate::session::Refused444;

/// The name the Host lists for this Client after pairing.
pub const DEVICE_NAME: &str = "lumen";

/// One row of the Host list: a saved Host, a discovered one, or both.
#[derive(Clone, Debug, PartialEq)]
pub struct HostRow {
    pub name: String,
    /// Empty for a typed address that has not answered yet.
    pub unique_id: String,
    /// Addresses, the preferred one first.
    pub addresses: Vec<String>,
    /// Where the first address came from ("added", "LAN", "Tailscale").
    pub route: &'static str,
    pub saved: bool,
    pub paired: bool,
    /// It was paired, but the Host no longer knows this Client: not `paired` until it is paired again.
    pub forgot_us: bool,
    /// Answered the last discovery.
    pub online: bool,
    /// Busy streaming to someone (from the last discovery).
    pub busy: bool,
    /// The saved MAC address for Wake (saved while the Host was online and paired).
    pub mac: Option<MacAddress>,
}

impl HostRow {
    /// True when the row shows Wake: the Host is offline and its MAC is saved.
    pub fn offers_wake(&self) -> bool {
        !self.online && self.mac.is_some()
    }
}

/// What an offline row says beside Wake.
pub const WAKE_LAN_ONLY: &str = "Wake works on a LAN only";

/// Why a Host that was paired takes no Connect, in plain words.
pub const FORGOT_US: &str =
    "The computer no longer knows this device. Pair with it again to connect.";

fn route_name(source: Source) -> &'static str {
    match source {
        Source::Manual => "added",
        Source::Mdns => "LAN",
        Source::Tailscale => "Tailscale",
    }
}

/// `host:port`, with brackets for IPv6.
pub fn join_address(address: &str, port: u16) -> String {
    if address.contains(':') {
        format!("[{address}]:{port}")
    } else {
        format!("{address}:{port}")
    }
}

/// The Host list: saved Hosts first (in their saved order), each marked online when discovery found it, then the
/// discovered Hosts nobody saved yet.
pub fn merge_hosts(config: &AppConfig, discovered: &[DiscoveredHost]) -> Vec<HostRow> {
    let found = |h: &SavedHost| -> Option<&DiscoveredHost> {
        discovered.iter().find(|d| {
            (!h.unique_id.is_empty() && d.unique_id == h.unique_id)
                || d.addresses
                    .iter()
                    .any(|a| h.addresses.contains(&join_address(&a.address, a.port)))
        })
    };
    let mut rows: Vec<HostRow> = config
        .hosts
        .iter()
        .map(|h| {
            let d = found(h);
            let mut addresses = h.addresses.clone();
            for a in d.iter().flat_map(|d| &d.addresses) {
                let joined = join_address(&a.address, a.port);
                if !addresses.contains(&joined) {
                    addresses.push(joined);
                }
            }
            HostRow {
                name: if h.name.is_empty() {
                    h.addresses.first().cloned().unwrap_or_default()
                } else {
                    h.name.clone()
                },
                unique_id: if h.unique_id.is_empty() {
                    d.map(|d| d.unique_id.clone()).unwrap_or_default()
                } else {
                    h.unique_id.clone()
                },
                addresses,
                route: "added",
                saved: true,
                paired: h.paired,
                forgot_us: !h.paired && config.forgot_us.contains(&h.unique_id),
                online: d.is_some(),
                busy: d.is_some_and(|d| d.info.busy()),
                mac: h.mac.as_deref().and_then(|m| m.parse().ok()),
            }
        })
        .collect();
    fold_same_host(&mut rows, config);
    for d in discovered {
        if rows.iter().any(|r| r.unique_id == d.unique_id) {
            continue;
        }
        rows.push(HostRow {
            name: d.info.hostname.clone(),
            unique_id: d.unique_id.clone(),
            addresses: d
                .addresses
                .iter()
                .map(|a| join_address(&a.address, a.port))
                .collect(),
            route: d
                .addresses
                .first()
                .map(|a| route_name(a.source))
                .unwrap_or("LAN"),
            saved: false,
            paired: false,
            forgot_us: false,
            online: true,
            busy: d.info.busy(),
            mac: None,
        });
    }
    rows
}

/// The Host with this `uniqueid` answered 401: saves it as not paired and returns the Host list to show. The Host
/// just answered, so its row is online even when the last discovery did not find it.
pub fn host_forgot_us(
    config: &mut AppConfig,
    discovered: &[DiscoveredHost],
    unique_id: &str,
) -> Vec<HostRow> {
    config.host_forgot_us(unique_id);
    let mut rows = merge_hosts(config, discovered);
    for row in rows.iter_mut().filter(|r| r.unique_id == unique_id) {
        row.online = true;
    }
    rows
}

/// Folds saved rows with the same `uniqueid` into the first of them (B27): a Host added by one typed address and
/// paired by another is saved twice until discovery tells lumen they are one Host. The row is paired when either
/// is, keeps every address, and takes the name of an entry that has one. `rows` are in `config.hosts` order.
fn fold_same_host(rows: &mut Vec<HostRow>, config: &AppConfig) {
    let mut named: Vec<bool> = config.hosts.iter().map(|h| !h.name.is_empty()).collect();
    let mut i = 0;
    while i < rows.len() {
        let first = rows[..i]
            .iter()
            .position(|r| !r.unique_id.is_empty() && r.unique_id == rows[i].unique_id);
        let Some(first) = first else {
            i += 1;
            continue;
        };
        let row = rows.remove(i);
        let row_named = named.remove(i);
        let into = &mut rows[first];
        if !named[first] && row_named {
            into.name = row.name;
            named[first] = true;
        }
        for a in row.addresses {
            if !into.addresses.contains(&a) {
                into.addresses.push(a);
            }
        }
        into.paired |= row.paired;
        into.forgot_us = !into.paired && (into.forgot_us || row.forgot_us);
        into.online |= row.online;
        into.busy |= row.busy;
        if into.mac.is_none() {
            into.mac = row.mac;
        }
    }
}

/// What to search: every saved address, plus mDNS and Tailscale peers unless the settings turn them off.
pub fn discover_config(config: &AppConfig) -> DiscoverConfig {
    let defaults = DiscoverConfig::default();
    DiscoverConfig {
        manual: config
            .hosts
            .iter()
            .flat_map(|h| h.addresses.iter().cloned())
            .collect(),
        mdns: if config.settings.discover_lan {
            defaults.mdns
        } else {
            None
        },
        tailscale: if config.settings.discover_tailscale {
            defaults.tailscale
        } else {
            TailscaleSource::Off
        },
        tailnet_names: config.hosts.iter().map(|h| h.name.clone()).collect(),
        ..defaults
    }
}

/// Looks for Hosts (see [`discover_config`]).
pub async fn discover_hosts(config: &AppConfig) -> Vec<DiscoveredHost> {
    discover::discover(&discover_config(config)).await
}

/// A fresh 4-digit pairing PIN that lumen shows and the person types on the Host.
pub fn generate_pin() -> String {
    format!("{:04}", OsRng.next_u32() % 10_000)
}

/// The Client's `uniqueid` from the config.
pub fn client_id(config: &AppConfig) -> UniqueId {
    UniqueId::parse(&config.client_id).unwrap_or_else(UniqueId::random)
}

/// The IP address of `host` (a name or an address, IPv6 with or without brackets).
pub async fn resolve(host: &str, port: u16) -> Result<IpAddr, String> {
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    if let Ok(ip) = bare.parse() {
        return Ok(ip);
    }
    let mut addrs = tokio::net::lookup_host((bare, port))
        .await
        .map_err(|e| format!("resolve {host}: {e}"))?;
    addrs
        .next()
        .map(|a| a.ip())
        .ok_or_else(|| format!("resolve {host}: no address"))
}

/// Where Pair looks for a Host: the addresses to try, in order, and the `uniqueid` of its row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PairTarget {
    pub addresses: Vec<String>,
    /// Empty when no row has the address, or its Host never answered yet.
    pub unique_id: String,
}

impl PairTarget {
    /// Pair with `address`: itself first, then the other addresses of the row that has it, in the row's order.
    pub fn new(rows: &[HostRow], address: &str) -> PairTarget {
        // A typed address may leave out the port.
        let full = |a: &str| match discover::parse_address(a) {
            Ok((host, port)) => join_address(&host, port),
            Err(_) => a.to_string(),
        };
        let asked = full(address);
        let row = rows
            .iter()
            .find(|r| r.addresses.iter().any(|a| full(a) == asked));
        let others = row.iter().flat_map(|r| &r.addresses);
        let others = others.filter(|a| full(a) != asked).cloned();
        PairTarget {
            addresses: std::iter::once(address.to_string()).chain(others).collect(),
            unique_id: row.map(|r| r.unique_id.clone()).unwrap_or_default(),
        }
    }
}

/// The address to pair on: the first of `target` where its Host answers. Another Host may answer at an address of
/// the row (a LAN address on somebody else's LAN): it is taken only when the row's own Host answers nowhere, as a
/// Host that was installed again has a new `uniqueid`.
pub async fn address_to_pair(config: &AppConfig, target: &PairTarget) -> Result<String, String> {
    // Nothing to choose: pairing itself says what is wrong with the address.
    if let [only] = target.addresses.as_slice() {
        return Ok(only.clone());
    }
    let mut other_host = None;
    let mut last_error = "the Host has no address".to_string();
    for address in &target.addresses {
        let attempt = async {
            let (name, port) = discover::parse_address(address).map_err(|e| e.to_string())?;
            let client =
                HostClient::new(&name, port, client_id(config)).map_err(|e| e.to_string())?;
            client.server_info_http().await.map_err(|e| e.to_string())
        };
        match attempt.await {
            Ok(info) if target.unique_id.is_empty() || info.unique_id == target.unique_id => {
                return Ok(address.clone());
            }
            Ok(_) => other_host = other_host.or_else(|| Some(address.clone())),
            Err(e) => last_error = format!("{address}: {e}"),
        }
    }
    other_host.ok_or(last_error)
}

/// Pairs with the Host at `address` using `pin` (which the person types on the Host), saves the Host
/// certificate and returns the Host to save in the list. Waits for as long as the person takes; dropping the
/// future cancels the pairing on the Host.
pub async fn pair_host(
    store: &ConfigStore,
    config: &AppConfig,
    address: &str,
    pin: &str,
) -> Result<SavedHost, String> {
    let (host, port) = discover::parse_address(address).map_err(|e| e.to_string())?;
    let identity = store.identity().map_err(|e| e.to_string())?;
    let client = HostClient::new(&host, port, client_id(config)).map_err(|e| e.to_string())?;
    let paired = lumen_proto::pair(&client, &identity, pin, DEVICE_NAME)
        .await
        .map_err(|e| {
            if e.is_wrong_pin() {
                "the PIN typed on the Host did not match".to_string()
            } else {
                e.to_string()
            }
        })?;
    save_paired(store, &host, port, paired)
}

/// Pairs with the Apollo Host at `address` using its one-time `pin` and the `passphrase` set with it, when
/// nobody sits at the Host; otherwise as [`pair_host`].
pub async fn pair_host_otp(
    store: &ConfigStore,
    config: &AppConfig,
    address: &str,
    pin: &str,
    passphrase: &str,
) -> Result<SavedHost, String> {
    let (host, port) = discover::parse_address(address).map_err(|e| e.to_string())?;
    let identity = store.identity().map_err(|e| e.to_string())?;
    let client = HostClient::new(&host, port, client_id(config)).map_err(|e| e.to_string())?;
    let paired = lumen_proto::pair_otp(&client, &identity, pin, passphrase, DEVICE_NAME)
        .await
        .map_err(|e| {
            if e.is_wrong_pin() {
                "the one-time PIN or its passphrase did not match, or the PIN expired (it lasts 3 minutes)"
                    .to_string()
            } else {
                e.to_string()
            }
        })?;
    save_paired(store, &host, port, paired)
}

/// Saves a paired Host's certificate and returns the Host to save in the list.
fn save_paired(
    store: &ConfigStore,
    host: &str,
    port: u16,
    paired: lumen_proto::Paired,
) -> Result<SavedHost, String> {
    let unique_id = paired.server_info.unique_id.clone();
    store
        .save_host_cert(&unique_id, &paired.host_cert_der)
        .map_err(|e| e.to_string())?;
    Ok(SavedHost {
        name: paired.server_info.hostname.clone(),
        unique_id,
        addresses: vec![join_address(host, port)],
        paired: true,
        // Pairing reads serverinfo over plain HTTP, which hides the MAC: the first Connect saves it.
        mac: None,
    })
}

/// A Host reached over pinned HTTPS.
#[derive(Clone)]
pub struct Connected {
    pub client: HostClient,
    pub info: ServerInfo,
    /// The address the Stream goes to.
    pub ip: IpAddr,
    /// The codecs whose 4:4:4 this device's decoder refused since lumen connected.
    pub refused_444: Refused444,
    /// The app lumen started on this Host and has shown no picture of yet.
    pub unseen_app: UnseenApp,
    /// Set when the Host was frozen as its Stream was lost.
    pub froze_before: FrozeBefore,
}

/// Why a Host gave no Stream.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConnectError {
    /// The Host no longer knows this Client: only pairing again helps.
    ForgotUs,
    /// Anything else, in words to show.
    Other(String),
}

impl From<HostError> for ConnectError {
    fn from(e: HostError) -> Self {
        if e.host_forgot_us() {
            ConnectError::ForgotUs
        } else {
            ConnectError::Other(e.to_string())
        }
    }
}

impl From<String> for ConnectError {
    fn from(why: String) -> Self {
        ConnectError::Other(why)
    }
}

impl From<ConnectError> for String {
    fn from(e: ConnectError) -> Self {
        match e {
            ConnectError::ForgotUs => FORGOT_US.to_string(),
            ConnectError::Other(why) => why,
        }
    }
}

/// Reaches a paired Host on the first of its addresses that answers, over HTTPS pinned to its saved certificate.
pub async fn connect(
    store: &ConfigStore,
    config: &AppConfig,
    host: &SavedHost,
) -> Result<Connected, ConnectError> {
    if !host.paired || host.unique_id.is_empty() {
        return Err(format!("{} is not paired yet", host.name).into());
    }
    let identity = store.identity().map_err(|e| e.to_string())?;
    let cert = store
        .load_host_cert(&host.unique_id)
        .map_err(|e| format!("{e}: pair with the Host again"))?;
    let mut last_error = format!("{} has no address", host.name);
    for address in &host.addresses {
        let attempt = async {
            let (name, port) = discover::parse_address(address).map_err(|e| e.to_string())?;
            let plain =
                HostClient::new(&name, port, client_id(config)).map_err(|e| e.to_string())?;
            // Over plain HTTP anyone may answer at this address: a 401 there is not the Host's.
            let http_info = plain.server_info_http().await.map_err(|e| e.to_string())?;
            let client = plain.pinned(&identity, &cert, http_info.https_port)?;
            let info = client.server_info().await?;
            if !info.paired {
                return Err(ConnectError::ForgotUs);
            }
            let ip = resolve(&name, port).await?;
            Ok::<_, ConnectError>(Connected { client, info, ip, refused_444: Refused444::default(), unseen_app: UnseenApp::default(), froze_before: FrozeBefore::default() })
        };
        match attempt.await {
            Ok(c) => return Ok(c),
            // It has the Host's certificate, so it is the Host: another address would say the same.
            Err(ConnectError::ForgotUs) => return Err(ConnectError::ForgotUs),
            Err(ConnectError::Other(e)) => last_error = format!("{address}: {e}"),
        }
    }
    Err(last_error.into())
}

/// Sends Wake to the Host of `row`: the magic packet for its saved MAC, broadcast on the LAN and sent to
/// every address the row knows (names are looked up; one that does not resolve is left out). Returns how
/// many packets went out.
pub async fn wake_host(row: &HostRow) -> Result<usize, String> {
    let mac = row.mac.ok_or_else(|| {
        format!(
            "{} has no saved MAC address: Connect once while it is on",
            row.name
        )
    })?;
    let mut known = Vec::new();
    for address in &row.addresses {
        let Ok((name, port)) = discover::parse_address(address) else {
            continue;
        };
        if let Ok(ip) = resolve(&name, port).await {
            known.push(std::net::SocketAddr::new(ip, port));
        }
    }
    lumen_proto::wake::wake(mac, &known)
        .await
        .map_err(|e| e.to_string())
}

/// The app to stream: "Desktop" when the Host lists it, else the first app.
pub async fn desktop_app(client: &HostClient) -> Result<App, ConnectError> {
    let apps = client.app_list().await?;
    pick_desktop(&apps)
        .cloned()
        .ok_or_else(|| "the Host lists no app".to_string().into())
}

/// "Desktop" from an app list, else the first app.
pub fn pick_desktop(apps: &[App]) -> Option<&App> {
    apps.iter()
        .find(|a| a.title.eq_ignore_ascii_case("Desktop"))
        .or_else(|| apps.first())
}
