//! The Host's HTTP API (docs/protocol.md sections 1 and 3): `serverinfo`, `applist`, `launch`, `resume` and
//! `cancel`, with their XML replies parsed for Sunshine and Apollo.
//!
//! [`HostClient`] talks plain HTTP until it is [pinned](HostClient::pinned): then it uses HTTPS with the Client's
//! certificate and accepts only the Host certificate received at pairing (see [`crate::pair`]).
//!
//! Secrets: `/launch` and `/resume` carry the Stream's AES key in the query, so no URL is ever logged or put in
//! an error (errors drop the URL).

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use lumen_crypto::{AesKey, ClientIdentity};
use rand_core::{OsRng, RngCore};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, WebPkiSupportedAlgorithms};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, SignatureScheme};

/// Timeout for ordinary requests (section 1).
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);
/// Timeout for `/launch` and `/resume`, which wait for the Host's encoder to start.
pub const LAUNCH_TIMEOUT: Duration = Duration::from_secs(20);
/// The Host's default HTTP port; HTTPS is 5 below it unless `serverinfo` says otherwise.
pub const DEFAULT_HTTP_PORT: u16 = 47989;
/// Apollo's placeholder app id when the Client may not list apps (section 3.2).
pub const APOLLO_PERMISSION_DENIED_APP_ID: u32 = 114514;

/// Why a request to the Host failed. Never holds a URL (they can carry the Stream key).
#[derive(Debug, thiserror::Error)]
pub enum HostError {
    #[error("could not reach the Host: {0}")]
    Transport(String),
    #[error("the Host did not answer within {0:?}")]
    Timeout(Duration),
    #[error("the Host answered HTTP {0}")]
    Http(u16),
    #[error("the Host refused the request: {code} {message}")]
    Status { code: u32, message: String },
    #[error("the Host's reply is not valid XML: {0}")]
    Xml(String),
    #[error("the Host's reply has no or a bad `{0}`")]
    Field(&'static str),
    #[error("TLS setup failed: {0}")]
    Tls(String),
    #[error("this needs HTTPS: pair with the Host first")]
    NotPinned,
    #[error("the Host refused clipboard access: {0}")]
    ClipboardRefused(ClipboardRefusal),
}

/// Why Apollo turned down a clipboard request (`APO nvhttp.cpp getClipboard/setClipboard`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ClipboardRefusal {
    /// HTTP 401: this Client lacks `view` plus `clipboard_read` (get) or `clipboard_set` (set). Apollo also
    /// answers 401 when it does not know the Client's certificate, so this can mean "not paired" too.
    NoPermission,
    /// HTTP 403: this Client has no connected Stream; the clipboard only works during one.
    NoStream,
}

impl fmt::Display for ClipboardRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ClipboardRefusal::NoPermission => "this Client has no clipboard permission (or is not paired)",
            ClipboardRefusal::NoStream => "this Client has no connected Stream",
        })
    }
}

impl HostError {
    /// The Host answered 401: it does not know this Client's certificate (any more). A refused clipboard request
    /// is not one of these, as Apollo's 401 there can also mean a missing permission.
    pub fn host_forgot_us(&self) -> bool {
        matches!(self, HostError::Status { code: 401, .. } | HostError::Http(401))
    }

    fn from_reqwest(e: reqwest::Error, timeout: Option<Duration>) -> Self {
        let e = e.without_url();
        if e.is_timeout() {
            return HostError::Timeout(timeout.unwrap_or_default());
        }
        let mut msg = e.to_string();
        let mut src = std::error::Error::source(&e);
        while let Some(s) = src {
            msg.push_str(": ");
            msg.push_str(&s.to_string());
            src = s.source();
        }
        HostError::Transport(msg)
    }
}

/// Lowercase hex of `bytes`.
pub fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push(DIGITS[(b >> 4) as usize] as char);
        s.push(DIGITS[(b & 15) as usize] as char);
    }
    s
}

/// Bytes from hex (either case).
pub fn unhex(s: &str) -> Option<Vec<u8>> {
    let s = s.trim();
    if !s.len().is_multiple_of(2) {
        return None;
    }
    let digit = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
    s.as_bytes().chunks(2).map(|p| Some(digit(p[0])? << 4 | digit(p[1])?)).collect()
}

/// A Client's `uniqueid`: 16 hex characters it chooses once and keeps (section 2.4: random, not the shared
/// `0123456789ABCDEF`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct UniqueId(String);

impl UniqueId {
    /// A new random id.
    pub fn random() -> Self {
        let mut b = [0u8; 8];
        OsRng.fill_bytes(&mut b);
        Self(hex(&b))
    }

    /// A stored id: 16 hex characters.
    pub fn parse(s: &str) -> Option<Self> {
        (s.len() == 16 && s.bytes().all(|b| b.is_ascii_hexdigit())).then(|| Self(s.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for UniqueId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

fn request_uuid() -> String {
    let mut b = [0u8; 16];
    OsRng.fill_bytes(&mut b);
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    hex(&b)
}

/// The Host's `appversion`: four dotted integers, the last may be negative (`7.1.431.-1`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct AppVersion(pub [i32; 4]);

impl AppVersion {
    pub fn parse(s: &str) -> Option<Self> {
        let mut out = [0i32; 4];
        let mut parts = s.trim().split('.');
        for slot in &mut out {
            match parts.next() {
                Some(p) => *slot = p.trim().parse().ok()?,
                None => break,
            }
        }
        Some(Self(out))
    }

    pub fn major(&self) -> i32 {
        self.0[0]
    }
}

/// Which Host software answered, as far as `serverinfo` tells.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HostKind {
    Sunshine,
    /// Apollo: `serverinfo` has its extra fields (section 9).
    Apollo,
}

/// Bits of Apollo's permission bitmask ([`ServerInfo::permission`], section 9.2) that lumen acts on.
pub mod permission {
    pub const INPUT_TOUCH: u32 = 0x200;
    pub const INPUT_MOUSE: u32 = 0x800;
    /// Keys and typed text.
    pub const INPUT_KEYBOARD: u32 = 0x1000;
    /// The Client may set the Host's clipboard.
    pub const CLIPBOARD_SET: u32 = 0x1_0000;
    /// The Client may read the Host's clipboard.
    pub const CLIPBOARD_READ: u32 = 0x2_0000;
}

/// The parsed `serverinfo` reply (section 3.1).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ServerInfo {
    pub hostname: String,
    pub app_version: AppVersion,
    pub gfe_version: String,
    pub unique_id: String,
    pub https_port: Option<u16>,
    pub external_port: Option<u16>,
    /// `None` when the Host does not reveal it (plain HTTP answers `00:00:00:00:00:00`).
    pub mac: Option<String>,
    pub local_ip: Option<String>,
    pub external_ip: Option<String>,
    pub codec_mode_support: u32,
    pub max_luma_pixels_hevc: u64,
    /// True when the HTTPS Client is accepted (always false over plain HTTP).
    pub paired: bool,
    /// The raw `currentgame`; see [`ServerInfo::running_app`].
    pub current_game: u32,
    pub state: String,
    /// Apollo: the Client's permission bitmask (section 9.2). `None` on Sunshine (treat as all allowed).
    pub permission: Option<u32>,
    pub virtual_display_capable: Option<bool>,
    pub virtual_display_driver_ready: Option<bool>,
    /// Apollo: named server commands; the index is the id.
    pub server_commands: Vec<String>,
    pub current_game_uuid: Option<String>,
}

impl ServerInfo {
    /// Parse a `serverinfo` XML reply (checks `status_code`).
    pub fn parse(xml: &str) -> Result<Self, HostError> {
        let reply = Reply::parse(xml)?;
        let text = |t: &str| reply.text(t).unwrap_or_default().to_string();
        let opt = |t: &str| reply.text(t).filter(|s| !s.is_empty()).map(str::to_string);
        let num = |t: &str| reply.text(t).and_then(|s| s.trim().parse::<u64>().ok());
        let bool_field = |t: &str| reply.text(t).map(|s| matches!(s.trim(), "1" | "true" | "True"));
        let app_version = AppVersion::parse(reply.text("appversion").ok_or(HostError::Field("appversion"))?)
            .ok_or(HostError::Field("appversion"))?;
        Ok(Self {
            hostname: text("hostname"),
            app_version,
            gfe_version: text("GfeVersion"),
            unique_id: text("uniqueid"),
            https_port: num("HttpsPort").and_then(|p| u16::try_from(p).ok()).filter(|&p| p != 0),
            external_port: num("ExternalPort").and_then(|p| u16::try_from(p).ok()).filter(|&p| p != 0),
            mac: opt("mac").filter(|m| m != "00:00:00:00:00:00"),
            local_ip: opt("LocalIP"),
            external_ip: opt("ExternalIP"),
            codec_mode_support: num("ServerCodecModeSupport").unwrap_or(0) as u32,
            max_luma_pixels_hevc: num("MaxLumaPixelsHEVC").unwrap_or(0),
            paired: num("PairStatus") == Some(1),
            current_game: num("currentgame").unwrap_or(0) as u32,
            state: text("state"),
            permission: num("Permission").map(|p| p as u32),
            virtual_display_capable: bool_field("VirtualDisplayCapable"),
            virtual_display_driver_ready: bool_field("VirtualDisplayDriverReady"),
            server_commands: reply.all_text("ServerCommand"),
            current_game_uuid: opt("currentgameuuid"),
        })
    }

    /// Sunshine or Apollo, from Apollo's extra fields.
    pub fn kind(&self) -> HostKind {
        if self.permission.is_some() || self.virtual_display_capable.is_some() || self.current_game_uuid.is_some() {
            HostKind::Apollo
        } else {
            HostKind::Sunshine
        }
    }

    /// True when the Host lets this Client do what `bit` (of [`permission`]) stands for. A Host without
    /// permissions (Sunshine) allows everything.
    pub fn allows(&self, bit: u32) -> bool {
        self.permission.is_none_or(|p| p & bit != 0)
    }

    /// True when the Host is streaming (`state` ends with `_SERVER_BUSY`).
    pub fn busy(&self) -> bool {
        self.state.ends_with("_SERVER_BUSY")
    }

    /// The running app's id, trusted only while the Host is busy (the Host keeps stale values).
    pub fn running_app(&self) -> Option<u32> {
        (self.busy() && self.current_game != 0).then_some(self.current_game)
    }
}

/// One entry of `applist` (section 3.2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct App {
    pub id: u32,
    pub title: String,
    pub hdr_supported: bool,
    /// Apollo only.
    pub uuid: Option<String>,
    /// Apollo only.
    pub idx: Option<u32>,
}

impl App {
    /// Apollo's placeholder entry when the Client lacks the list permission.
    pub fn is_permission_denied(&self) -> bool {
        self.id == APOLLO_PERMISSION_DENIED_APP_ID
    }
}

/// Parse an `applist` XML reply.
pub fn parse_app_list(xml: &str) -> Result<Vec<App>, HostError> {
    let doc = roxmltree::Document::parse(xml).map_err(|e| HostError::Xml(e.to_string()))?;
    check_status(&doc)?;
    let child = |n: roxmltree::Node, t: &str| {
        n.children().find(|c| c.has_tag_name(t)).and_then(|c| c.text()).map(|s| s.trim().to_string())
    };
    doc.root_element()
        .children()
        .filter(|n| n.has_tag_name("App"))
        .map(|n| {
            Ok(App {
                id: child(n, "ID").and_then(|s| s.parse().ok()).ok_or(HostError::Field("ID"))?,
                title: child(n, "AppTitle").unwrap_or_default(),
                hdr_supported: child(n, "IsHdrSupported").as_deref() == Some("1"),
                uuid: child(n, "UUID").filter(|s| !s.is_empty()),
                idx: child(n, "IDX").and_then(|s| s.parse().ok()),
            })
        })
        .collect()
}

/// What to start with `/launch` or `/resume` (section 3.3). Gamepad and HDR fields are sent as neutral defaults.
#[derive(Clone, Debug)]
pub struct LaunchRequest {
    /// App id from `applist` (ignored by `/resume`).
    pub app_id: u32,
    /// Apollo: address the app by UUID instead.
    pub app_uuid: Option<String>,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    /// The Stream's AES key (`rikey`). Secret.
    pub key: AesKey,
    /// `rikeyid`: the first 4 bytes of the IV, as a big-endian i32.
    pub key_id: i32,
    /// Play audio on the Host too.
    pub host_audio: bool,
    /// Let the Host change its own resolution to match.
    pub sops: bool,
    /// `(channelMask << 16) | channelCount`; stereo by default.
    pub surround_audio_info: u32,
    /// Apollo: create a virtual display for this Stream.
    pub virtual_display: Option<bool>,
    /// Apollo: scale factor in percent (100 = 1.0).
    pub scale_factor: Option<u32>,
    /// Foundation-Sunshine: stream this physical display (an id from [`crate::displays`]), sent as
    /// `useVdd=0&display_name=<id>`. Other Hosts ignore it.
    pub display_name: Option<String>,
}

impl LaunchRequest {
    /// Stereo audio on this side only, the Host's resolution left alone.
    pub fn new(app_id: u32, width: u32, height: u32, fps: u32, key: AesKey, key_id: i32) -> Self {
        Self {
            app_id,
            app_uuid: None,
            width,
            height,
            fps,
            key,
            key_id,
            host_audio: false,
            sops: false,
            surround_audio_info: 0x3_0002,
            virtual_display: None,
            scale_factor: None,
            display_name: None,
        }
    }

    fn query(&self, launch: bool) -> Vec<(&'static str, String)> {
        let mut q = Vec::new();
        if launch {
            q.push(("appid", self.app_id.to_string()));
            if let Some(uuid) = &self.app_uuid {
                q.push(("appuuid", uuid.clone()));
            }
        }
        q.extend([
            ("mode", format!("{}x{}x{}", self.width, self.height, self.fps)),
            ("additionalStates", "1".into()),
            ("sops", u8::from(self.sops).to_string()),
            ("rikey", hex(self.key.as_bytes())),
            ("rikeyid", self.key_id.to_string()),
            ("localAudioPlayMode", u8::from(self.host_audio).to_string()),
            ("surroundAudioInfo", self.surround_audio_info.to_string()),
            ("remoteControllersBitmap", "0".into()),
            ("gcmap", "0".into()),
            ("gcpersist", "0".into()),
            ("hdrMode", "0".into()),
            ("corever", "1".into()),
            ("continuousAudio", "0".into()),
        ]);
        if let Some(v) = self.virtual_display {
            q.push(("virtualDisplay", u8::from(v).to_string()));
        }
        if let Some(s) = self.scale_factor {
            q.push(("scaleFactor", s.to_string()));
        }
        if let Some(display) = &self.display_name {
            q.push(("useVdd", "0".into()));
            q.push(("display_name", display.clone()));
        }
        q
    }
}

/// The reply to `/launch` or `/resume`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchReply {
    /// `sessionUrl0`: the RTSP URL (`rtspenc://` when encrypted).
    pub session_url: String,
}

/// Parse a `/launch` or `/resume` reply.
pub fn parse_launch(xml: &str) -> Result<LaunchReply, HostError> {
    let reply = Reply::parse(xml)?;
    let ok = reply.text("gamesession").or(reply.text("resume")).map(str::trim);
    if matches!(ok, Some("0")) {
        return Err(HostError::Status { code: 0, message: "the Host did not start the session".into() });
    }
    let url = reply.text("sessionUrl0").map(str::trim).filter(|s| !s.is_empty()).ok_or(HostError::Field("sessionUrl0"))?;
    Ok(LaunchReply { session_url: url.to_string() })
}

/// A parsed XML reply whose `status_code` is 200: the root's children by tag.
pub(crate) struct Reply<'a> {
    doc: roxmltree::Document<'a>,
}

fn check_status(doc: &roxmltree::Document) -> Result<(), HostError> {
    let root = doc.root_element();
    if !root.has_tag_name("root") {
        return Err(HostError::Xml("root element is not <root>".into()));
    }
    let code = match root.attribute("status_code") {
        Some(c) => c.trim().parse::<u32>().map_err(|_| HostError::Field("status_code"))?,
        None => 200,
    };
    if code != 200 {
        let message = root.attribute("status_message").unwrap_or_default().to_string();
        return Err(HostError::Status { code, message });
    }
    Ok(())
}

impl<'a> Reply<'a> {
    pub(crate) fn parse(xml: &'a str) -> Result<Self, HostError> {
        let doc = roxmltree::Document::parse(xml).map_err(|e| HostError::Xml(e.to_string()))?;
        check_status(&doc)?;
        Ok(Self { doc })
    }

    /// Text of the first child element `tag` of the root (empty element = `Some("")`).
    pub(crate) fn text(&self, tag: &str) -> Option<&str> {
        self.doc.root_element().children().find(|c| c.has_tag_name(tag)).map(|c| c.text().unwrap_or(""))
    }

    fn all_text(&self, tag: &str) -> Vec<String> {
        self.doc
            .root_element()
            .children()
            .filter(|c| c.has_tag_name(tag))
            .map(|c| c.text().unwrap_or("").trim().to_string())
            .collect()
    }
}

/// Accepts exactly the Host certificate received at pairing; checks the handshake signatures with its key.
#[derive(Debug)]
struct PinnedHost {
    cert: CertificateDer<'static>,
    algorithms: WebPkiSupportedAlgorithms,
}

impl ServerCertVerifier for PinnedHost {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        if end_entity.as_ref() == self.cert.as_ref() {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(rustls::Error::InvalidCertificate(rustls::CertificateError::ApplicationVerificationFailure))
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(message, cert, dss, &self.algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.algorithms.supported_schemes()
    }
}

/// The rustls crypto provider: the process-wide default, which the application installs at start-up
/// (for example `rustls::crypto::ring::default_provider().install_default()`).
///
/// lumen-proto picks no crypto backend itself, as rustls advises for libraries: ring and aws-lc-rs both
/// compile C, which the iOS cross-check on Linux cannot build, so the choice belongs to each app build.
fn tls_provider() -> Result<Arc<CryptoProvider>, HostError> {
    CryptoProvider::get_default().cloned().ok_or_else(|| {
        HostError::Tls("no rustls crypto provider installed: the application must install one at start-up".into())
    })
}

/// A TLS config that trusts no server, for the plain-HTTP client (reqwest builds TLS even when it is unused).
fn trust_nothing_tls_config() -> Result<rustls::ClientConfig, HostError> {
    Ok(rustls::ClientConfig::builder_with_provider(tls_provider()?)
        .with_safe_default_protocol_versions()
        .map_err(|e| HostError::Tls(e.to_string()))?
        .with_root_certificates(rustls::RootCertStore::empty())
        .with_no_client_auth())
}

/// The rustls Client config for a paired Host: present `identity`, accept only `host_cert_der`.
pub fn pinned_tls_config(identity: &ClientIdentity, host_cert_der: &[u8]) -> Result<rustls::ClientConfig, HostError> {
    let provider = tls_provider()?;
    let verifier = PinnedHost {
        cert: CertificateDer::from(host_cert_der.to_vec()),
        algorithms: provider.signature_verification_algorithms,
    };
    let key = identity.key_pkcs8_der().map_err(|e| HostError::Tls(e.to_string()))?;
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.to_vec()));
    let mut config = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| HostError::Tls(e.to_string()))?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(verifier))
        .with_client_auth_cert(vec![CertificateDer::from(identity.cert_der().to_vec())], key)
        .map_err(|e| HostError::Tls(e.to_string()))?;
    // No TLS session resumption: Sunshine (checked on 2026.1210) ends a resumed handshake with an
    // InternalError alert, so every connection after the first one would fail.
    config.resumption = rustls::client::Resumption::disabled();
    Ok(config)
}

/// A connection to one Host's HTTP API.
#[derive(Clone)]
pub struct HostClient {
    host: String,
    http_port: u16,
    https_port: u16,
    unique_id: UniqueId,
    plain: reqwest::Client,
    tls: Option<reqwest::Client>,
    /// See [`HostClient::host_forgot_us`]; shared by the clones of one pinned connection.
    forgot_us: Arc<AtomicBool>,
}

impl fmt::Debug for HostClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HostClient")
            .field("host", &self.host)
            .field("http_port", &self.http_port)
            .field("https_port", &self.https_port)
            .field("pinned", &self.tls.is_some())
            .finish_non_exhaustive()
    }
}

fn builder() -> reqwest::ClientBuilder {
    // No idle connection pool: Apollo (checked on 0.4.6) closes each connection after its answer without a
    // `Connection: close` header, so a pooled connection is dead and the next request on it fails at once.
    reqwest::Client::builder().no_proxy().redirect(reqwest::redirect::Policy::none()).pool_max_idle_per_host(0)
}

impl HostClient {
    /// An unpaired connection over plain HTTP to `host` (a name, IPv4 or IPv6 address) on its HTTP port.
    pub fn new(host: &str, http_port: u16, unique_id: UniqueId) -> Result<Self, HostError> {
        let plain = builder().use_preconfigured_tls(trust_nothing_tls_config()?).build().map_err(|e| HostError::from_reqwest(e, None))?;
        let host = host.trim_start_matches('[').trim_end_matches(']');
        let host = if host.contains(':') { format!("[{host}]") } else { host.to_string() };
        Ok(Self { host, http_port, https_port: http_port.saturating_sub(5), unique_id, plain, tls: None, forgot_us: Arc::default() })
    }

    /// The same Host over HTTPS: present `identity`, trust only `host_cert_der` (from pairing), on `https_port`
    /// (`serverinfo`'s `HttpsPort`; `None` keeps the default of HTTP port - 5).
    pub fn pinned(
        &self,
        identity: &ClientIdentity,
        host_cert_der: &[u8],
        https_port: Option<u16>,
    ) -> Result<Self, HostError> {
        let config = pinned_tls_config(identity, host_cert_der)?;
        let tls = builder().use_preconfigured_tls(config).build().map_err(|e| HostError::from_reqwest(e, None))?;
        let mut out = self.clone();
        out.tls = Some(tls);
        out.forgot_us = Arc::default();
        if let Some(p) = https_port {
            out.https_port = p;
        }
        Ok(out)
    }

    pub fn unique_id(&self) -> &UniqueId {
        &self.unique_id
    }

    pub fn https_port(&self) -> u16 {
        self.https_port
    }

    pub fn is_pinned(&self) -> bool {
        self.tls.is_some()
    }

    /// A request over HTTPS (of this client or a clone of it) got a 401: the Host no longer knows this Client.
    pub fn host_forgot_us(&self) -> bool {
        self.forgot_us.load(Ordering::Relaxed)
    }

    /// GET `path` with the common fields and `query`; returns the body. `timeout: None` waits for ever.
    pub(crate) async fn get(
        &self,
        https: bool,
        path: &str,
        query: &[(&str, String)],
        timeout: Option<Duration>,
    ) -> Result<String, HostError> {
        let (client, scheme, port) = if https {
            (self.tls.as_ref().ok_or(HostError::NotPinned)?, "https", self.https_port)
        } else {
            (&self.plain, "http", self.http_port)
        };
        let mut url = format!("{scheme}://{}:{port}{path}?uniqueid={}&uuid={}", self.host, self.unique_id, request_uuid());
        for (k, v) in query {
            url.push('&');
            url.push_str(k);
            url.push('=');
            url.push_str(&encode(v));
        }
        tracing::debug!(path, https, "host request");
        let mut req = client.get(url);
        if let Some(t) = timeout {
            req = req.timeout(t);
        }
        let resp = req.send().await.map_err(|e| HostError::from_reqwest(e, timeout))?;
        let status = resp.status();
        let body = resp.text().await.map_err(|e| HostError::from_reqwest(e, timeout))?;
        // The 401 is the HTTP status, the XML's own `status_code`, or both.
        if https && (status.as_u16() == 401 || Reply::parse(&body).is_err_and(|e| e.host_forgot_us())) {
            self.forgot_us.store(true, Ordering::Relaxed);
        }
        if !status.is_success() {
            // Hosts answer errors as XML with a status_code; prefer that when there is one.
            if let Err(e @ HostError::Status { .. }) = Reply::parse(&body) {
                return Err(e);
            }
            return Err(HostError::Http(status.as_u16()));
        }
        Ok(body)
    }

    /// `serverinfo`: over HTTPS when pinned (pair status and MAC are only there), else plain HTTP.
    pub async fn server_info(&self) -> Result<ServerInfo, HostError> {
        let body = self.get(self.is_pinned(), "/serverinfo", &[], Some(REQUEST_TIMEOUT)).await?;
        ServerInfo::parse(&body)
    }

    /// `serverinfo` over plain HTTP, also for an unpaired Host.
    pub async fn server_info_http(&self) -> Result<ServerInfo, HostError> {
        let body = self.get(false, "/serverinfo", &[], Some(REQUEST_TIMEOUT)).await?;
        ServerInfo::parse(&body)
    }

    /// `applist` (HTTPS).
    pub async fn app_list(&self) -> Result<Vec<App>, HostError> {
        let body = self.get(true, "/applist", &[], Some(REQUEST_TIMEOUT)).await?;
        parse_app_list(&body)
    }

    /// `launch` (HTTPS): start an app and a Stream.
    pub async fn launch(&self, request: &LaunchRequest) -> Result<LaunchReply, HostError> {
        let body = self.get(true, "/launch", &request.query(true), Some(LAUNCH_TIMEOUT)).await?;
        parse_launch(&body)
    }

    /// `resume` (HTTPS): a new Stream to the running app, with a new key.
    pub async fn resume(&self, request: &LaunchRequest) -> Result<LaunchReply, HostError> {
        let body = self.get(true, "/resume", &request.query(false), Some(LAUNCH_TIMEOUT)).await?;
        parse_launch(&body)
    }

    /// `cancel` (HTTPS): end every Stream and quit the running app. True when the Host says it did.
    pub async fn cancel(&self) -> Result<bool, HostError> {
        let body = self.get(true, "/cancel", &[], Some(REQUEST_TIMEOUT)).await?;
        Ok(Reply::parse(&body)?.text("cancel").map(str::trim) == Some("1"))
    }

    /// Apollo's clipboard (HTTPS, section 9.5): the Host clipboard's text. Only during a Stream of this Client.
    pub async fn clipboard_text(&self) -> Result<String, HostError> {
        self.clipboard(None).await
    }

    /// Apollo's clipboard (HTTPS, section 9.5): set the Host clipboard to `text`. Only during a Stream of this Client.
    pub async fn set_clipboard_text(&self, text: &str) -> Result<(), HostError> {
        self.clipboard(Some(text.to_string())).await.map(drop)
    }

    /// GET (`body: None`) or POST `/actions/clipboard?type=text`; the body is plain text, not XML.
    async fn clipboard(&self, body: Option<String>) -> Result<String, HostError> {
        let client = self.tls.as_ref().ok_or(HostError::NotPinned)?;
        let url = format!(
            "https://{}:{}/actions/clipboard?uniqueid={}&uuid={}&type=text",
            self.host,
            self.https_port,
            self.unique_id,
            request_uuid()
        );
        tracing::debug!(set = body.is_some(), "host clipboard request");
        let req = match body {
            Some(text) => client.post(url).header(reqwest::header::CONTENT_TYPE, "text/plain; charset=utf-8").body(text),
            None => client.get(url),
        };
        let timeout = Some(REQUEST_TIMEOUT);
        let resp = req.timeout(REQUEST_TIMEOUT).send().await.map_err(|e| HostError::from_reqwest(e, timeout))?;
        let status = resp.status().as_u16();
        match status {
            401 => return Err(HostError::ClipboardRefused(ClipboardRefusal::NoPermission)),
            403 => return Err(HostError::ClipboardRefused(ClipboardRefusal::NoStream)),
            _ => {}
        }
        let text = resp.text().await.map_err(|e| HostError::from_reqwest(e, timeout))?;
        if !(200..300).contains(&status) {
            return Err(HostError::Http(status));
        }
        Ok(text)
    }
}

/// Percent-encode a query value (unreserved characters stay).
fn encode(v: &str) -> String {
    let mut s = String::with_capacity(v.len());
    for b in v.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            s.push(b as char);
        } else {
            s.push_str(&format!("%{b:02X}"));
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trip() {
        assert_eq!(hex(&[0, 0xab, 0x10]), "00ab10");
        assert_eq!(unhex("00AB10"), Some(vec![0, 0xab, 0x10]));
        assert_eq!(unhex("0g"), None);
        assert_eq!(unhex("abc"), None);
    }

    #[test]
    fn app_version_with_negative_part() {
        assert_eq!(AppVersion::parse("7.1.431.-1"), Some(AppVersion([7, 1, 431, -1])));
        assert_eq!(AppVersion::parse("7.1").unwrap().major(), 7);
        assert_eq!(AppVersion::parse("x"), None);
    }

    #[test]
    fn encode_escapes_reserved() {
        assert_eq!(encode("my pc&x=1"), "my%20pc%26x%3D1");
        assert_eq!(encode("abc-1.2_~"), "abc-1.2_~");
    }

    fn fixture(name: &str) -> String {
        // Cargo sets this at run time too; the compiled path may be a checkout that is gone (T92).
        let root = std::env::var("CARGO_MANIFEST_DIR")
            .unwrap_or_else(|_| env!("CARGO_MANIFEST_DIR").to_owned());
        let path = format!("{root}/tests/fixtures/{name}");
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {path}: {e}"))
    }

    #[test]
    fn sunshine_serverinfo_over_http() {
        let info = ServerInfo::parse(&fixture("sunshine-serverinfo-http.xml")).unwrap();
        assert_eq!(info.hostname, "lumen-test-host");
        assert_eq!(info.app_version, AppVersion([7, 1, 431, -1]));
        assert_eq!(info.https_port, Some(57984));
        assert_eq!(info.external_port, Some(57989));
        assert_eq!(info.mac, None, "plain HTTP hides the MAC");
        assert!(!info.paired);
        assert_eq!(info.codec_mode_support, 262145);
        assert_eq!(info.kind(), HostKind::Sunshine);
        assert!(!info.busy());
        assert_eq!(info.running_app(), None);
        assert_eq!(info.permission, None);
    }

    #[test]
    fn sunshine_serverinfo_over_https() {
        let info = ServerInfo::parse(&fixture("sunshine-serverinfo-https.xml")).unwrap();
        assert!(info.paired);
        assert_eq!(info.mac.as_deref(), Some("16:00:18:77:44:06"));
        assert_eq!(info.local_ip.as_deref(), Some("172.17.0.3"));
    }

    #[test]
    fn apollo_serverinfo() {
        let info = ServerInfo::parse(&fixture("apollo-serverinfo-https.xml")).unwrap();
        assert_eq!(info.kind(), HostKind::Apollo);
        assert_eq!(info.permission, Some(0x0310_1800));
        assert_eq!(info.virtual_display_capable, Some(true));
        assert_eq!(info.virtual_display_driver_ready, Some(false));
        assert_eq!(info.server_commands, ["Lock screen", "Sleep"]);
        assert!(info.busy());
        assert_eq!(info.running_app(), Some(2));
        assert_eq!(info.current_game_uuid.as_deref(), Some("8E1C3E4A-1111-4222-8333-944455556666"));
        assert_eq!(info.max_luma_pixels_hevc, 1_869_449_984);
    }

    #[test]
    fn stale_currentgame_is_ignored_when_free() {
        let xml = r#"<root status_code="200"><appversion>7.1.431.-1</appversion><currentgame>5</currentgame><state>SUNSHINE_SERVER_FREE</state></root>"#;
        assert_eq!(ServerInfo::parse(xml).unwrap().running_app(), None);
    }

    #[test]
    fn applists() {
        let apps = parse_app_list(&fixture("sunshine-applist.xml")).unwrap();
        assert_eq!(apps, [App { id: 881448767, title: "Desktop".into(), hdr_supported: false, uuid: None, idx: None }]);

        let apps = parse_app_list(&fixture("apollo-applist.xml")).unwrap();
        assert_eq!(apps.len(), 2);
        assert_eq!(apps[1].title, "Virtual Desktop");
        assert!(apps[1].hdr_supported);
        assert_eq!(apps[1].uuid.as_deref(), Some("0B9E0F5C-7777-4888-8999-AAAABBBBCCCC"));
        assert_eq!(apps[1].idx, Some(1));

        let apps = parse_app_list(&fixture("apollo-applist-denied.xml")).unwrap();
        assert!(apps[0].is_permission_denied());
        assert_eq!(apps[0].uuid, None);
    }

    #[test]
    fn error_status_is_an_error() {
        let err = parse_app_list(&fixture("sunshine-pair-invalid-uniqueid.xml")).unwrap_err();
        assert!(matches!(err, HostError::Status { code: 400, ref message } if message == "Invalid uniqueid"), "{err:?}");
        assert!(matches!(ServerInfo::parse("<root"), Err(HostError::Xml(_))));
        assert!(matches!(ServerInfo::parse("<root status_code=\"200\"/>"), Err(HostError::Field("appversion"))));
    }

    #[test]
    fn launch_replies() {
        let ok = r#"<root status_code="200"><sessionUrl0>rtspenc://172.17.0.3:58010</sessionUrl0><gamesession>1</gamesession></root>"#;
        assert_eq!(parse_launch(ok).unwrap().session_url, "rtspenc://172.17.0.3:58010");
        let resumed = r#"<root status_code="200"><sessionUrl0>rtspenc://h:48010</sessionUrl0><resume>1</resume></root>"#;
        assert!(parse_launch(resumed).is_ok());
        let busy = r#"<root status_code="400" status_message="An app is already running on this host"><gamesession>0</gamesession></root>"#;
        assert!(matches!(parse_launch(busy), Err(HostError::Status { code: 400, .. })));
    }

    #[test]
    fn launch_query_has_neutral_gaming_fields_and_no_key_in_debug() {
        let mut req = LaunchRequest::new(7, 2560, 1440, 60, AesKey::from_bytes([0xab; 16]), -2);
        req.virtual_display = Some(true);
        let q: std::collections::HashMap<_, _> = req.query(true).into_iter().collect();
        assert_eq!(q["appid"], "7");
        assert_eq!(q["mode"], "2560x1440x60");
        assert_eq!(q["rikey"], "ab".repeat(16));
        assert_eq!(q["rikeyid"], "-2");
        assert_eq!(q["corever"], "1");
        assert_eq!(q["surroundAudioInfo"], "196610");
        for k in ["gcmap", "remoteControllersBitmap", "gcpersist", "hdrMode"] {
            assert_eq!(q[k], "0", "{k}");
        }
        assert_eq!(q["virtualDisplay"], "1");
        assert!(!req.query(false).iter().any(|(k, _)| *k == "appid"));
        assert!(!format!("{req:?}").contains("abab"));
    }

    #[test]
    fn launch_query_names_the_display_only_when_asked() {
        let mut req = LaunchRequest::new(7, 1920, 1080, 60, AesKey::from_bytes([1; 16]), 1);
        assert!(!req.query(true).iter().any(|(k, _)| *k == "display_name" || *k == "useVdd"));
        req.display_name = Some(r"\\.\DISPLAY2".into());
        for launch in [true, false] {
            let q: std::collections::HashMap<_, _> = req.query(launch).into_iter().collect();
            assert_eq!(q["useVdd"], "0");
            assert_eq!(q["display_name"], r"\\.\DISPLAY2");
        }
    }

    #[test]
    fn no_crypto_provider_is_a_clear_error() {
        // Nothing in the unit tests installs a provider (tests/pair_mock.rs does, in its own process).
        let err = HostClient::new("127.0.0.1", DEFAULT_HTTP_PORT, UniqueId::random()).unwrap_err();
        assert!(matches!(err, HostError::Tls(ref m) if m.contains("provider")), "{err:?}");
    }

    #[test]
    fn unique_id_parse() {
        assert!(UniqueId::parse("0123456789abcdef").is_some());
        assert!(UniqueId::parse("0123").is_none());
        assert_eq!(UniqueId::random().as_str().len(), 16);
    }
}
