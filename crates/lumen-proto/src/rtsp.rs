//! Stream setup over RTSP (docs/protocol.md section 4).
//!
//! After `/launch` or `/resume` the Client runs the RTSP handshake against the Host: OPTIONS, DESCRIBE (the Host
//! says what it can do), SETUP for audio, video and control (the Host gives each port and the ping payloads),
//! ANNOUNCE (the Client sends its stream config as SDP) and PLAY. Each request uses its own TCP connection, as
//! Sunshine closes the socket after each reply. With an `rtspenc://` URL every message is sealed with
//! AES-128-GCM under the Stream's key (section 4.1).
//!
//! lumen only speaks to Hosts at app version 7.1.431 or newer (section 12), so only that path is written:
//! `streamid=control/13/0`, one `PLAY /`, the encrypted control stream (`useReliableUdp` 13).
//!
//! Secrets: the Stream's key never appears in logs or errors.

use std::fmt;
use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use aes_gcm::aead::{AeadInPlace, KeyInit};
use aes_gcm::{Aes128Gcm, Nonce, Tag};
use lumen_crypto::AesKey;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

/// The Host's RTSP port when the session URL names none.
pub const DEFAULT_RTSP_PORT: u16 = 48010;
/// Fallback ports when a SETUP reply has no `server_port` (section 0).
pub const DEFAULT_VIDEO_PORT: u16 = 47998;
/// See [`DEFAULT_VIDEO_PORT`].
pub const DEFAULT_CONTROL_PORT: u16 = 47999;
/// See [`DEFAULT_VIDEO_PORT`].
pub const DEFAULT_AUDIO_PORT: u16 = 48000;
/// `X-GS-ClientVersion` for Gen 7 Hosts.
pub const RTSP_CLIENT_VERSION: u32 = 14;
/// How long one RTSP request (connect, send, reply) may take.
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
/// Bytes the Host puts in front of each encrypted video packet (`ENC_VIDEO_HEADER`: 12-byte IV, u32 frame
/// number, 16-byte tag), taken off the packet size when video is encrypted.
pub const ENCRYPTED_VIDEO_HEADER_LEN: u32 = 32;
/// Video packet size on a local network.
pub const LOCAL_PACKET_SIZE: u32 = 1392;
/// Video packet size for a remote Host (smaller, to stay under tunnel MTUs).
pub const REMOTE_PACKET_SIZE: u32 = 1024;
/// The SETUP targets and the ANNOUNCE target (7.1.431 and newer).
pub const AUDIO_TARGET: &str = "streamid=audio/0/0";
/// See [`AUDIO_TARGET`].
pub const VIDEO_TARGET: &str = "streamid=video/0/0";
/// See [`AUDIO_TARGET`].
pub const CONTROL_TARGET: &str = "streamid=control/13/0";

/// Largest RTSP message accepted from the Host.
const MAX_MESSAGE_LEN: usize = 1 << 20;
/// Top bit of the first word of an encrypted RTSP message.
const ENCRYPTED_BIT: u32 = 0x8000_0000;
/// Encrypted RTSP header: type-and-length, sequence number, tag.
const ENCRYPTED_HEADER_LEN: usize = 4 + 4 + 16;
/// Bitrate at which surround audio may use the high-quality layout (kbps).
const HIGH_AUDIO_BITRATE_KBPS: u32 = 15_000;
const IF_MODIFIED_SINCE: &str = "Thu, 01 Jan 1970 00:00:00 GMT";

/// Why setting up a Stream over RTSP failed.
#[derive(Debug, thiserror::Error)]
pub enum RtspError {
    #[error("the Host's session URL is not usable: {0}")]
    Url(String),
    #[error("the stream config is not usable: {0}")]
    Config(&'static str),
    #[error("RTSP {step} failed: {source}")]
    Io {
        step: &'static str,
        #[source]
        source: std::io::Error,
    },
    #[error("RTSP {step} timed out")]
    Timeout { step: &'static str },
    #[error("the Host's reply to RTSP {step} is malformed: {reason}")]
    Malformed { step: &'static str, reason: &'static str },
    #[error("the Host answered RTSP {step} with status {code}")]
    Status { step: &'static str, code: u16 },
    #[error("an encrypted RTSP message did not decrypt (wrong key or damaged)")]
    Decrypt,
    #[error("the Host does not offer an encrypted control stream, which lumen requires")]
    NoControlEncryption,
    #[error("the Host does not offer the {0} codec")]
    CodecUnsupported(VideoCodec),
}

// ---------------------------------------------------------------------------------------------------------------
// Stream config

/// The video codec the Client asks the Host to encode with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VideoCodec {
    H264,
    Hevc,
    Av1,
}

impl VideoCodec {
    /// `x-nv-vqos[0].bitStreamFormat`.
    pub fn bit_stream_format(self) -> u32 {
        match self {
            VideoCodec::H264 => 0,
            VideoCodec::Hevc => 1,
            VideoCodec::Av1 => 2,
        }
    }
}

impl fmt::Display for VideoCodec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            VideoCodec::H264 => "H.264",
            VideoCodec::Hevc => "HEVC",
            VideoCodec::Av1 => "AV1",
        })
    }
}

/// The `SS_ENC_*` bits: which parts of the Stream are encrypted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct EncryptionFlags(pub u32);

impl EncryptionFlags {
    /// The encrypted control stream (v2 IVs).
    pub const CONTROL_V2: EncryptionFlags = EncryptionFlags(0x01);
    /// Video packets.
    pub const VIDEO: EncryptionFlags = EncryptionFlags(0x02);
    /// Audio packets.
    pub const AUDIO: EncryptionFlags = EncryptionFlags(0x04);

    /// Every bit of `other` is set.
    pub fn contains(self, other: EncryptionFlags) -> bool {
        self.0 & other.0 == other.0
    }

    /// Both sets of bits.
    pub fn with(self, other: EncryptionFlags) -> EncryptionFlags {
        EncryptionFlags(self.0 | other.0)
    }
}

/// What the Client asks the Host for: the size, rate, codec and the rest of the ANNOUNCE (section 4.4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StreamConfig {
    /// Stream width in pixels. A Portrait mode Stream simply has `height > width` (e.g. 1080x1920).
    pub width: u32,
    /// Stream height in pixels.
    pub height: u32,
    /// Frames per second.
    pub fps: u32,
    /// The person's video bitrate in kbps.
    pub bitrate_kbps: u32,
    pub codec: VideoCodec,
    /// Ask for YUV 4:4:4 instead of 4:2:0 (sharper text). Only ask when the Host's `ServerCodecModeSupport`
    /// lists a 4:4:4 mode for the codec and the decoder can take it.
    pub yuv444: bool,
    /// Full-range Rec. 709 colour instead of limited range.
    pub full_range: bool,
    /// The Host is reached over the internet or a tunnel: smaller packets, a little bitrate kept back, no
    /// DSCP tagging.
    pub remote: bool,
    /// Video packet size in bytes before the encryption header is taken off; `None` picks
    /// [`LOCAL_PACKET_SIZE`] or [`REMOTE_PACKET_SIZE`]. Must be a multiple of 16.
    pub packet_size: Option<u32>,
    /// Encrypt video and audio whenever the Host can (the control stream is always encrypted).
    pub encrypt_media: bool,
    /// Audio channel count (2, 6 or 8) and its channel mask.
    pub audio_channels: u32,
    /// See [`audio_channels`](Self::audio_channels).
    pub audio_channel_mask: u32,
    /// Audio packet length in ms: 5 (lowest latency) or 10.
    pub audio_packet_ms: u32,
    /// The decoder can recover from invalidated reference frames, so the Host may use many references.
    pub reference_frame_invalidation: bool,
    /// Ask the encoder for intra refresh instead of whole IDR frames.
    pub intra_refresh: bool,
}

impl StreamConfig {
    /// A desktop Stream: stereo audio, full-range colour, 4:2:0, media encryption on.
    pub fn new(width: u32, height: u32, fps: u32, bitrate_kbps: u32, codec: VideoCodec) -> Self {
        StreamConfig {
            width,
            height,
            fps,
            bitrate_kbps,
            codec,
            yuv444: false,
            full_range: true,
            remote: false,
            packet_size: None,
            encrypt_media: true,
            audio_channels: 2,
            audio_channel_mask: 0x3,
            audio_packet_ms: 5,
            reference_frame_invalidation: false,
            intra_refresh: false,
        }
    }

    fn validate(&self) -> Result<(), RtspError> {
        if self.width == 0 || self.height == 0 || self.width > 16384 || self.height > 16384 {
            return Err(RtspError::Config("width and height must be between 1 and 16384"));
        }
        if self.fps == 0 || self.fps > 1000 {
            return Err(RtspError::Config("fps must be between 1 and 1000"));
        }
        if self.bitrate_kbps == 0 {
            return Err(RtspError::Config("bitrate must not be zero"));
        }
        if let Some(size) = self.packet_size
            && (size % 16 != 0 || !(256..=4096).contains(&size))
        {
            return Err(RtspError::Config("packet size must be a multiple of 16 between 256 and 4096"));
        }
        if !matches!(self.audio_channels, 2 | 6 | 8) {
            return Err(RtspError::Config("audio channels must be 2, 6 or 8"));
        }
        if !matches!(self.audio_packet_ms, 5 | 10) {
            return Err(RtspError::Config("audio packet length must be 5 or 10 ms"));
        }
        Ok(())
    }

    /// Packet size before the encryption header comes off.
    fn base_packet_size(&self) -> u32 {
        self.packet_size.unwrap_or(if self.remote { REMOTE_PACKET_SIZE } else { LOCAL_PACKET_SIZE })
    }

    /// The video bitrate the Host is told: 80% of the person's (the rest goes to FEC), 500 kbps less when
    /// remote, at most 100 Mbps.
    pub fn host_bitrate_kbps(&self) -> u32 {
        let mut kbps = (self.bitrate_kbps as u64 * 4 / 5) as u32;
        if self.remote && kbps > 500 {
            kbps -= 500;
        }
        kbps.min(100_000)
    }
}

// ---------------------------------------------------------------------------------------------------------------
// DESCRIBE

/// What the Host says it can do in its DESCRIBE reply (section 4.3).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HostCapabilities {
    /// `x-ss-general.featureFlags`: bit 0x01 pen and touch events.
    pub feature_flags: u32,
    pub encryption_supported: EncryptionFlags,
    pub encryption_requested: EncryptionFlags,
    /// The encoder can invalidate reference frames.
    pub reference_frame_invalidation: bool,
    pub hevc: bool,
    pub av1: bool,
    /// Each `surround-params=` value, in the Host's order.
    pub surround_params: Vec<String>,
}

impl HostCapabilities {
    /// Read the DESCRIBE reply's SDP.
    pub fn parse(sdp: &str) -> Self {
        let mut caps = HostCapabilities::default();
        for line in sdp.lines() {
            let line = line.trim();
            let attr = line.strip_prefix("a=").unwrap_or(line);
            let number = |prefix: &str| attr.strip_prefix(prefix).and_then(|v| v.trim().parse::<u32>().ok());
            if let Some(v) = number("x-ss-general.featureFlags:") {
                caps.feature_flags = v;
            } else if let Some(v) = number("x-ss-general.encryptionSupported:") {
                caps.encryption_supported = EncryptionFlags(v);
            } else if let Some(v) = number("x-ss-general.encryptionRequested:") {
                caps.encryption_requested = EncryptionFlags(v);
            } else if let Some(v) = number("x-nv-video[0].refPicInvalidation:") {
                caps.reference_frame_invalidation = v != 0;
            }
            if attr.contains("sprop-parameter-sets=AAAAAU") {
                caps.hevc = true;
            }
            if attr.contains("AV1/90000") {
                caps.av1 = true;
            }
            if let Some(i) = attr.find("surround-params=") {
                let v = attr[i + "surround-params=".len()..].split_whitespace().next().unwrap_or("");
                if !v.is_empty() {
                    caps.surround_params.push(v.to_string());
                }
            }
        }
        caps
    }

    /// The Host takes pen and touch events.
    pub fn pen_touch(&self) -> bool {
        self.feature_flags & 0x01 != 0
    }

    /// The Host offers the codec (H.264 always).
    pub fn supports(&self, codec: VideoCodec) -> bool {
        match codec {
            VideoCodec::H264 => true,
            VideoCodec::Hevc => self.hevc,
            VideoCodec::Av1 => self.av1,
        }
    }

    /// The Host lists high-quality surround layouts besides the standard stereo, 5.1 and 7.1.
    fn high_quality_surround(&self) -> bool {
        self.surround_params.len() > 3
    }
}

// ---------------------------------------------------------------------------------------------------------------
// ANNOUNCE

/// The encryption the Client turns on: always the control stream (lumen refuses a Host without it), and video
/// and audio when the Host supports them and either the Client wants them or the Host asks for them.
pub fn negotiate_encryption(host: &HostCapabilities, config: &StreamConfig) -> Result<EncryptionFlags, RtspError> {
    if !host.encryption_supported.contains(EncryptionFlags::CONTROL_V2) {
        return Err(RtspError::NoControlEncryption);
    }
    let mut enabled = EncryptionFlags::CONTROL_V2;
    for part in [EncryptionFlags::VIDEO, EncryptionFlags::AUDIO] {
        let wanted = config.encrypt_media || host.encryption_requested.contains(part);
        if wanted && host.encryption_supported.contains(part) {
            enabled = enabled.with(part);
        }
    }
    Ok(enabled)
}

/// The `packetSize` announced: the base size less the encryption header when video is encrypted.
pub fn announced_packet_size(config: &StreamConfig, encryption: EncryptionFlags) -> u32 {
    let base = config.base_packet_size();
    if encryption.contains(EncryptionFlags::VIDEO) { base - ENCRYPTED_VIDEO_HEADER_LEN } else { base }
}

/// The `a=name:value` attributes of the ANNOUNCE body, in order (section 4.4, `MCC SdpGenerator.c` for a
/// Sunshine or Apollo Host at 7.1.431).
pub fn announce_attributes(
    config: &StreamConfig,
    host: &HostCapabilities,
    encryption: EncryptionFlags,
) -> Vec<(&'static str, String)> {
    let mut a: Vec<(&'static str, String)> = Vec::with_capacity(48);
    let mut put = |name: &'static str, value: String| a.push((name, value));

    // Client feature flags: per-frame FEC status (0x01) and the ping payload / connect data (0x02).
    put("x-ml-general.featureFlags", "3".into());
    put("x-ss-general.encryptionEnabled", encryption.0.to_string());
    put("x-ss-video[0].chromaSamplingType", if config.yuv444 { "1" } else { "0" }.into());
    put("x-ss-video[0].intraRefresh", if config.intra_refresh { "1" } else { "0" }.into());

    put("x-nv-video[0].clientViewportWd", config.width.to_string());
    put("x-nv-video[0].clientViewportHt", config.height.to_string());
    put("x-nv-video[0].maxFPS", config.fps.to_string());
    put("x-nv-video[0].packetSize", announced_packet_size(config, encryption).to_string());
    put("x-nv-video[0].rateControlMode", "4".into());
    put("x-nv-video[0].timeoutLengthMs", "7000".into());
    put("x-nv-video[0].framesWithInvalidRefThreshold", "0".into());

    let kbps = config.host_bitrate_kbps().to_string();
    put("x-nv-video[0].initialBitrateKbps", kbps.clone());
    put("x-nv-video[0].initialPeakBitrateKbps", kbps.clone());
    put("x-nv-vqos[0].bw.minimumBitrateKbps", kbps.clone());
    put("x-nv-vqos[0].bw.maximumBitrateKbps", kbps);
    put("x-ml-video.configuredBitrateKbps", config.bitrate_kbps.to_string());

    put("x-nv-vqos[0].fec.enable", "1".into());
    put("x-nv-vqos[0].videoQualityScoreUpdateTime", "5000".into());
    // No Wi-Fi priority mark on video or audio, on a local network too: with it, a laptop held the packets it
    // sends for about 5 s after a Wi-Fi roam (measured in R74 and B152).
    put("x-nv-vqos[0].qosTrafficType", "0".into());
    put("x-nv-aqos.qosTrafficType", "0".into());

    // Gen 5+ options at 7.1.431: RI encryption always (0x80), audio encryption (0x20) when on.
    let mut nv_flags = 0x07 | 0x80;
    if encryption.contains(EncryptionFlags::AUDIO) {
        nv_flags |= 0x20;
    }
    put("x-nv-general.featureFlags", nv_flags.to_string());
    put("x-nv-general.useReliableUdp", "13".into());
    put("x-nv-vqos[0].fec.minRequiredFecPackets", "2".into());
    put("x-nv-vqos[0].bllFec.enable", "0".into());
    put("x-nv-vqos[0].drc.enable", "0".into());
    put("x-nv-general.enableRecoveryMode", "0".into());

    put("x-nv-video[0].videoEncoderSlicesPerFrame", "1".into());
    // Legacy flag; left out for AV1, as moonlight-common-c does.
    match config.codec {
        VideoCodec::Hevc => put("x-nv-clientSupportHevc", "1".into()),
        VideoCodec::H264 => put("x-nv-clientSupportHevc", "0".into()),
        VideoCodec::Av1 => {}
    }
    put("x-nv-vqos[0].bitStreamFormat", config.codec.bit_stream_format().to_string());
    // SDR only: lumen has no HDR modes.
    put("x-nv-video[0].dynamicRangeMode", "0".into());
    put("x-nv-video[0].maxNumReferenceFrames", if config.reference_frame_invalidation { "0" } else { "1" }.into());
    put("x-nv-video[0].clientRefreshRateX100", (config.fps * 100).to_string());

    put("x-nv-audio.surround.numChannels", config.audio_channels.to_string());
    put("x-nv-audio.surround.channelMask", config.audio_channel_mask.to_string());
    put("x-nv-audio.surround.enable", if config.audio_channels > 2 { "1" } else { "0" }.into());
    let high_quality =
        config.audio_channels > 2 && config.bitrate_kbps >= HIGH_AUDIO_BITRATE_KBPS && host.high_quality_surround();
    put("x-nv-audio.surround.AudioQuality", if high_quality { "1" } else { "0" }.into());
    let packet_ms = if high_quality { 5 } else { config.audio_packet_ms };
    put("x-nv-aqos.packetDuration", packet_ms.to_string());

    // (colour space << 1) | colour range, Rec. 709.
    let csc = (1 << 1) | u32::from(config.full_range);
    put("x-nv-video[0].encoderCscMode", csc.to_string());
    a
}

/// The whole ANNOUNCE body: SDP header, the attributes, then the tail with the video port.
pub fn announce_sdp(attributes: &[(&str, String)], host: IpAddr, video_port: u16) -> String {
    let family = if host.is_ipv4() { "IPv4" } else { "IPv6" };
    let mut sdp =
        format!("v=0\r\no=android 0 {RTSP_CLIENT_VERSION} IN {family} {host}\r\ns=NVIDIA Streaming Client\r\n");
    for (name, value) in attributes {
        sdp.push_str("a=");
        sdp.push_str(name);
        sdp.push(':');
        sdp.push_str(value);
        sdp.push_str(" \r\n");
    }
    sdp.push_str(&format!("t=0 0\r\nm=video {video_port}  \r\n"));
    sdp
}

// ---------------------------------------------------------------------------------------------------------------
// Messages

/// One RTSP message: request or reply line, headers in order, body.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RtspMessage {
    /// `OPTIONS rtsp://… RTSP/1.0` or `RTSP/1.0 200 OK`.
    pub start_line: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl RtspMessage {
    /// The first header named `name`, ignoring case.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }

    /// A reply's status code.
    pub fn status(&self) -> Option<u16> {
        let mut parts = self.start_line.split_whitespace();
        if !parts.next()?.starts_with("RTSP/") {
            return None;
        }
        parts.next()?.parse().ok()
    }

    /// The text form (headers end in CRLF, then a blank line, then the body).
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = String::with_capacity(256);
        out.push_str(&self.start_line);
        out.push_str("\r\n");
        for (name, value) in &self.headers {
            out.push_str(name);
            out.push_str(": ");
            out.push_str(value);
            out.push_str("\r\n");
        }
        out.push_str("\r\n");
        let mut bytes = out.into_bytes();
        bytes.extend_from_slice(&self.body);
        bytes
    }

    /// Parse a whole message. The body is everything after the blank line (Sunshine sends no length on
    /// replies and closes the socket instead).
    pub fn parse(bytes: &[u8]) -> Option<RtspMessage> {
        let end = find_header_end(bytes)?;
        let head = std::str::from_utf8(&bytes[..end.0]).ok()?;
        let mut lines = head.split("\r\n").flat_map(|l| l.split('\n'));
        let start_line = lines.next()?.trim().to_string();
        if start_line.is_empty() {
            return None;
        }
        let headers = lines
            .filter(|l| !l.trim().is_empty())
            .filter_map(|l| {
                let (name, value) = l.split_once(':')?;
                Some((name.trim().to_string(), value.trim().to_string()))
            })
            .collect();
        Some(RtspMessage { start_line, headers, body: bytes[end.1..].to_vec() })
    }
}

/// Where the headers end: (end of the header text, start of the body).
fn find_header_end(bytes: &[u8]) -> Option<(usize, usize)> {
    if let Some(i) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
        return Some((i, i + 4));
    }
    bytes.windows(2).position(|w| w == b"\n\n").map(|i| (i, i + 2))
}

/// Which end sealed an encrypted message: byte 10 of the IV.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Client,
    Host,
}

impl Origin {
    fn byte(self) -> u8 {
        match self {
            Origin::Client => b'C',
            Origin::Host => b'H',
        }
    }
}

pub(crate) fn gcm(key: &AesKey) -> Aes128Gcm {
    Aes128Gcm::new(key.as_bytes().into())
}

/// The 12-byte GCM IV both RTSP and the control stream use: `seq` little-endian, zeros, origin, purpose.
pub(crate) fn gcm_iv(seq: u32, origin: Origin, purpose: u8) -> [u8; 12] {
    let mut iv = [0u8; 12];
    iv[..4].copy_from_slice(&seq.to_le_bytes());
    iv[10] = origin.byte();
    iv[11] = purpose;
    iv
}

/// Seal an RTSP message (section 4.1): header with length and `seq`, tag, ciphertext.
pub fn seal_rtsp(key: &AesKey, seq: u32, origin: Origin, plain: &[u8]) -> Vec<u8> {
    let mut data = plain.to_vec();
    let iv = gcm_iv(seq, origin, b'R');
    let tag = gcm(key)
        .encrypt_in_place_detached(Nonce::from_slice(&iv), &[], &mut data)
        .expect("AES-GCM sealing cannot fail for RTSP-sized messages");
    let mut out = Vec::with_capacity(ENCRYPTED_HEADER_LEN + data.len());
    out.extend_from_slice(&(ENCRYPTED_BIT | plain.len() as u32).to_be_bytes());
    out.extend_from_slice(&seq.to_be_bytes());
    out.extend_from_slice(&tag);
    out.extend_from_slice(&data);
    out
}

/// Open an encrypted RTSP message sealed by `origin`; returns its sequence number and plaintext.
pub fn open_rtsp(key: &AesKey, origin: Origin, frame: &[u8]) -> Result<(u32, Vec<u8>), RtspError> {
    if frame.len() < ENCRYPTED_HEADER_LEN {
        return Err(RtspError::Decrypt);
    }
    let word = u32::from_be_bytes(frame[0..4].try_into().unwrap());
    let seq = u32::from_be_bytes(frame[4..8].try_into().unwrap());
    let len = (word & !ENCRYPTED_BIT) as usize;
    if word & ENCRYPTED_BIT == 0 || frame.len() != ENCRYPTED_HEADER_LEN + len {
        return Err(RtspError::Decrypt);
    }
    let mut data = frame[ENCRYPTED_HEADER_LEN..].to_vec();
    let iv = gcm_iv(seq, origin, b'R');
    gcm(key)
        .decrypt_in_place_detached(Nonce::from_slice(&iv), &[], &mut data, Tag::from_slice(&frame[8..24]))
        .map_err(|_| RtspError::Decrypt)?;
    Ok((seq, data))
}

// ---------------------------------------------------------------------------------------------------------------
// Handshake

/// The `sessionUrl0` from `/launch`: whether RTSP is encrypted and the port to use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionUrl {
    /// `rtspenc://`.
    pub encrypted: bool,
    /// The address the Host wrote into the URL (often its LAN address, so the Client connects to the address
    /// it already uses for the Host instead).
    pub host: String,
    pub port: u16,
    /// The URL as given, used as the OPTIONS and DESCRIBE target.
    pub url: String,
}

impl SessionUrl {
    pub fn parse(url: &str) -> Result<SessionUrl, RtspError> {
        let url = url.trim();
        let (encrypted, rest) = if let Some(rest) = url.strip_prefix("rtspenc://") {
            (true, rest)
        } else if let Some(rest) = url.strip_prefix("rtsp://") {
            (false, rest)
        } else {
            return Err(RtspError::Url("not an rtsp:// or rtspenc:// URL".into()));
        };
        let authority = rest.split('/').next().unwrap_or("");
        let (host, port) = if let Some(after) = authority.strip_prefix('[') {
            let (host, tail) = after.split_once(']').ok_or_else(|| RtspError::Url("unclosed [ in host".into()))?;
            (host, tail.strip_prefix(':'))
        } else {
            match authority.rsplit_once(':') {
                Some((h, p)) if !h.contains(':') => (h, Some(p)),
                _ => (authority, None),
            }
        };
        if host.is_empty() {
            return Err(RtspError::Url("no host".into()));
        }
        let port = match port {
            Some(p) => p.parse().map_err(|_| RtspError::Url("bad port".into()))?,
            None => DEFAULT_RTSP_PORT,
        };
        Ok(SessionUrl { encrypted, host: host.to_string(), port, url: url.to_string() })
    }
}

/// What the handshake agreed: the ports and identifiers the streams need.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StreamSetup {
    /// The `Session` header value the Host gave.
    pub session_id: String,
    pub audio_port: u16,
    pub video_port: u16,
    pub control_port: u16,
    /// `X-SS-Ping-Payload` of the audio and video SETUP replies (for the UDP pings).
    pub audio_ping_payload: Option<[u8; 16]>,
    /// See [`audio_ping_payload`](Self::audio_ping_payload).
    pub video_ping_payload: Option<[u8; 16]>,
    /// `X-SS-Connect-Data` of the control SETUP reply (the ENet connect data).
    pub control_connect_data: Option<u32>,
    pub host: HostCapabilities,
    /// The encryption turned on.
    pub encryption: EncryptionFlags,
    /// The video packet size announced (header plus payload).
    pub packet_size: u32,
    /// The ANNOUNCE body sent.
    pub announce_sdp: String,
}

/// Seals the Client's RTSP messages with one key. AES-GCM breaks when two different messages share a key and a
/// sequence number, so whoever runs the handshake again with the same key keeps the same sealer: its numbers go on.
#[derive(Debug)]
pub struct RtspSealer {
    key: AesKey,
    /// The sequence number of the last message sealed.
    last_seq: u32,
}

impl RtspSealer {
    /// For a key that has sealed no RTSP message yet.
    pub fn new(key: AesKey) -> Self {
        RtspSealer { key, last_seq: 0 }
    }

    fn seal(&mut self, plain: &[u8]) -> Vec<u8> {
        self.last_seq += 1;
        seal_rtsp(&self.key, self.last_seq, Origin::Client, plain)
    }
}

/// Runs RTSP requests against one Host, numbering them and sealing them when encrypted.
struct RtspClient<'a> {
    addr: SocketAddr,
    url: &'a SessionUrl,
    sealer: &'a mut RtspSealer,
    cseq: u32,
}

impl RtspClient<'_> {
    async fn request(
        &mut self,
        step: &'static str,
        method: &str,
        target: &str,
        headers: &[(&str, &str)],
        body: &[u8],
    ) -> Result<RtspMessage, RtspError> {
        self.cseq += 1;
        let host = match self.addr.ip() {
            IpAddr::V4(ip) => ip.to_string(),
            IpAddr::V6(ip) => format!("[{ip}]"),
        };
        let mut message = RtspMessage {
            start_line: format!("{method} {target} RTSP/1.0"),
            headers: vec![
                ("CSeq".into(), self.cseq.to_string()),
                ("X-GS-ClientVersion".into(), RTSP_CLIENT_VERSION.to_string()),
                ("Host".into(), host),
            ],
            body: body.to_vec(),
        };
        message.headers.extend(headers.iter().map(|(n, v)| (n.to_string(), v.to_string())));
        if !body.is_empty() {
            // Sunshine matches this header name exactly.
            message.headers.push(("Content-length".into(), body.len().to_string()));
        }
        let mut wire = message.to_bytes();
        if self.url.encrypted {
            wire = self.sealer.seal(&wire);
        }
        let reply = tokio::time::timeout(REQUEST_TIMEOUT, self.exchange(step, &wire))
            .await
            .map_err(|_| RtspError::Timeout { step })??;
        let parsed = RtspMessage::parse(&reply).ok_or(RtspError::Malformed { step, reason: "not an RTSP reply" })?;
        let code = parsed.status().ok_or(RtspError::Malformed { step, reason: "no status line" })?;
        tracing::debug!(step, code, "RTSP reply");
        if code != 200 {
            return Err(RtspError::Status { step, code });
        }
        Ok(parsed)
    }

    /// One TCP connection: send the request, read the reply.
    async fn exchange(&self, step: &'static str, wire: &[u8]) -> Result<Vec<u8>, RtspError> {
        let io = |source| RtspError::Io { step, source };
        let mut stream = TcpStream::connect(self.addr).await.map_err(io)?;
        let _ = stream.set_nodelay(true);
        stream.write_all(wire).await.map_err(io)?;
        if self.url.encrypted {
            let mut head = [0u8; ENCRYPTED_HEADER_LEN];
            stream.read_exact(&mut head).await.map_err(io)?;
            let word = u32::from_be_bytes(head[0..4].try_into().unwrap());
            if word & ENCRYPTED_BIT == 0 {
                return Err(RtspError::Malformed { step, reason: "plain reply on an encrypted Stream" });
            }
            let len = (word & !ENCRYPTED_BIT) as usize;
            if len > MAX_MESSAGE_LEN {
                return Err(RtspError::Malformed { step, reason: "reply too long" });
            }
            let mut frame = head.to_vec();
            frame.resize(ENCRYPTED_HEADER_LEN + len, 0);
            stream.read_exact(&mut frame[ENCRYPTED_HEADER_LEN..]).await.map_err(io)?;
            let (_, plain) = open_rtsp(&self.sealer.key, Origin::Host, &frame)?;
            Ok(plain)
        } else {
            read_plain_reply(&mut stream, step).await
        }
    }
}

/// Read a plain reply: until the socket closes, or until the headers and a `Content-Length` body are in.
async fn read_plain_reply(stream: &mut TcpStream, step: &'static str) -> Result<Vec<u8>, RtspError> {
    let mut buf = Vec::with_capacity(2048);
    let mut chunk = [0u8; 4096];
    loop {
        let n = stream.read(&mut chunk).await.map_err(|source| RtspError::Io { step, source })?;
        if n == 0 {
            return Ok(buf);
        }
        buf.extend_from_slice(&chunk[..n]);
        if buf.len() > MAX_MESSAGE_LEN {
            return Err(RtspError::Malformed { step, reason: "reply too long" });
        }
        if let Some(message) = RtspMessage::parse(&buf)
            && let Some(len) = message.header("Content-Length").and_then(|v| v.parse::<usize>().ok())
            && message.body.len() >= len
        {
            return Ok(buf);
        }
    }
}

/// The number after `server_port=` in a `Transport` header.
fn server_port(reply: &RtspMessage) -> Option<u16> {
    let transport = reply.header("Transport")?;
    let rest = &transport[transport.find("server_port=")? + "server_port=".len()..];
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

fn ping_payload(reply: &RtspMessage) -> Option<[u8; 16]> {
    reply.header("X-SS-Ping-Payload")?.as_bytes().try_into().ok()
}

/// Run the RTSP handshake (section 4.2) with the Host at `host` (the address the Client already uses for it;
/// the port comes from `session_url`), sealing messages with `key` when the URL is `rtspenc://`. Only once per key:
/// to ask again with the same one, use [`setup_stream_with`].
pub async fn setup_stream(
    host: IpAddr,
    session_url: &str,
    key: &AesKey,
    config: &StreamConfig,
) -> Result<StreamSetup, RtspError> {
    setup_stream_with(host, session_url, &mut RtspSealer::new(key.clone()), config).await
}

/// [`setup_stream`] for a Client that may ask the Host again with the same key: every try takes the same `sealer`.
pub async fn setup_stream_with(
    host: IpAddr,
    session_url: &str,
    sealer: &mut RtspSealer,
    config: &StreamConfig,
) -> Result<StreamSetup, RtspError> {
    config.validate()?;
    let url = SessionUrl::parse(session_url)?;
    let mut client = RtspClient { addr: SocketAddr::new(host, url.port), url: &url, sealer, cseq: 0 };

    client.request("OPTIONS", "OPTIONS", &url.url, &[], &[]).await?;
    let describe = client
        .request(
            "DESCRIBE",
            "DESCRIBE",
            &url.url,
            &[("Accept", "application/sdp"), ("If-Modified-Since", IF_MODIFIED_SINCE)],
            &[],
        )
        .await?;
    let caps = HostCapabilities::parse(&String::from_utf8_lossy(&describe.body));
    if !caps.supports(config.codec) {
        return Err(RtspError::CodecUnsupported(config.codec));
    }
    let encryption = negotiate_encryption(&caps, config)?;

    let transport = ("Transport", "unicast;X-GS-ClientPort=50000-50001");
    let since = ("If-Modified-Since", IF_MODIFIED_SINCE);
    let audio = client.request("SETUP audio", "SETUP", AUDIO_TARGET, &[transport, since], &[]).await?;
    let session_id = audio
        .header("Session")
        .and_then(|s| s.split(';').next())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or(RtspError::Malformed { step: "SETUP audio", reason: "no Session header" })?;
    let session = ("Session", session_id.as_str());
    let video = client.request("SETUP video", "SETUP", VIDEO_TARGET, &[session, transport, since], &[]).await?;
    let control = client.request("SETUP control", "SETUP", CONTROL_TARGET, &[session, transport, since], &[]).await?;

    let video_port = server_port(&video).unwrap_or(DEFAULT_VIDEO_PORT);
    let attributes = announce_attributes(config, &caps, encryption);
    let sdp = announce_sdp(&attributes, host, video_port);
    client
        .request(
            "ANNOUNCE",
            "ANNOUNCE",
            CONTROL_TARGET,
            &[session, ("Content-type", "application/sdp")],
            sdp.as_bytes(),
        )
        .await?;
    client.request("PLAY", "PLAY", "/", &[session], &[]).await?;

    Ok(StreamSetup {
        audio_port: server_port(&audio).unwrap_or(DEFAULT_AUDIO_PORT),
        video_port,
        control_port: server_port(&control).unwrap_or(DEFAULT_CONTROL_PORT),
        audio_ping_payload: ping_payload(&audio),
        video_ping_payload: ping_payload(&video),
        control_connect_data: control.header("X-SS-Connect-Data").and_then(|v| v.trim().parse().ok()),
        session_id,
        packet_size: announced_packet_size(config, encryption),
        host: caps,
        encryption,
        announce_sdp: sdp,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const DESCRIBE: &str = "v=0\r\na=x-ss-general.featureFlags:3\r\na=x-ss-general.encryptionSupported:7\r\n\
        a=x-ss-general.encryptionRequested:0\r\na=x-nv-video[0].refPicInvalidation:1\r\n\
        a=fmtp:96 sprop-parameter-sets=AAAAAU\r\na=rtpmap:98 AV1/90000\r\n\
        a=fmtp:97 surround-params=21101\r\na=fmtp:97 surround-params=642012453\r\n";

    #[test]
    fn describe_reply_is_read() {
        let caps = HostCapabilities::parse(DESCRIBE);
        assert_eq!(caps.feature_flags, 3);
        assert!(caps.pen_touch());
        assert_eq!(caps.encryption_supported, EncryptionFlags(7));
        assert!(caps.reference_frame_invalidation && caps.hevc && caps.av1);
        assert_eq!(caps.surround_params, vec!["21101", "642012453"]);
    }

    #[test]
    fn encryption_needs_control_v2_and_follows_the_host() {
        let mut config = StreamConfig::new(1920, 1080, 60, 20_000, VideoCodec::H264);
        let mut caps = HostCapabilities { encryption_supported: EncryptionFlags(0x06), ..Default::default() };
        assert!(matches!(negotiate_encryption(&caps, &config), Err(RtspError::NoControlEncryption)));
        caps.encryption_supported = EncryptionFlags(0x07);
        assert_eq!(negotiate_encryption(&caps, &config).unwrap(), EncryptionFlags(0x07));
        config.encrypt_media = false;
        assert_eq!(negotiate_encryption(&caps, &config).unwrap(), EncryptionFlags(0x01));
        caps.encryption_requested = EncryptionFlags(0x06);
        assert_eq!(negotiate_encryption(&caps, &config).unwrap(), EncryptionFlags(0x07));
        caps.encryption_supported = EncryptionFlags(0x05);
        assert_eq!(negotiate_encryption(&caps, &config).unwrap(), EncryptionFlags(0x05));
    }

    #[test]
    fn packet_size_and_bitrate() {
        let mut config = StreamConfig::new(1920, 1080, 60, 20_000, VideoCodec::H264);
        assert_eq!(announced_packet_size(&config, EncryptionFlags(1)), 1392);
        assert_eq!(announced_packet_size(&config, EncryptionFlags(3)), 1360);
        assert_eq!(config.host_bitrate_kbps(), 16_000);
        config.remote = true;
        assert_eq!(announced_packet_size(&config, EncryptionFlags(1)), 1024);
        assert_eq!(config.host_bitrate_kbps(), 15_500);
        config.bitrate_kbps = 500_000;
        assert_eq!(config.host_bitrate_kbps(), 100_000);
    }

    #[test]
    fn no_wifi_priority_mark_is_asked_for() {
        let mut config = StreamConfig::new(1920, 1080, 60, 20_000, VideoCodec::H264);
        for remote in [false, true] {
            config.remote = remote;
            let attributes = announce_attributes(&config, &HostCapabilities::default(), EncryptionFlags(1));
            let sdp = announce_sdp(&attributes, IpAddr::from([192, 0, 2, 1]), 47998);
            for name in ["x-nv-vqos[0].qosTrafficType", "x-nv-aqos.qosTrafficType"] {
                let line = sdp.lines().find(|l| l.contains(name)).expect(name);
                assert_eq!(line.trim_end(), format!("a={name}:0"), "remote: {remote}");
            }
        }
    }

    #[test]
    fn config_is_checked() {
        let mut config = StreamConfig::new(1080, 1920, 60, 20_000, VideoCodec::Hevc);
        assert!(config.validate().is_ok());
        config.packet_size = Some(1000);
        assert!(config.validate().is_err());
        config.packet_size = None;
        config.width = 0;
        assert!(config.validate().is_err());
    }

    #[test]
    fn session_urls() {
        let u = SessionUrl::parse("rtspenc://192.168.1.5:48010").unwrap();
        assert!(u.encrypted);
        assert_eq!((u.host.as_str(), u.port), ("192.168.1.5", 48010));
        let u = SessionUrl::parse("rtsp://[fd7a::1]:48110/").unwrap();
        assert!(!u.encrypted);
        assert_eq!((u.host.as_str(), u.port), ("fd7a::1", 48110));
        assert_eq!(SessionUrl::parse("rtsp://host").unwrap().port, DEFAULT_RTSP_PORT);
        assert!(SessionUrl::parse("http://host:1").is_err());
    }

    #[test]
    fn messages_round_trip() {
        let msg = RtspMessage {
            start_line: "RTSP/1.0 200 OK".into(),
            headers: vec![("CSeq".into(), "3".into()), ("Session".into(), "DEADBEEFCAFE;timeout = 90".into())],
            body: b"v=0\r\n".to_vec(),
        };
        let parsed = RtspMessage::parse(&msg.to_bytes()).unwrap();
        assert_eq!(parsed, msg);
        assert_eq!(parsed.status(), Some(200));
        assert_eq!(parsed.header("session"), Some("DEADBEEFCAFE;timeout = 90"));
        let reply = RtspMessage::parse(b"RTSP/1.0 200 OK\r\nTransport: server_port=48998\r\n\r\n").unwrap();
        assert_eq!(server_port(&reply), Some(48998));
    }

    #[test]
    fn sealed_messages_open_only_with_the_right_origin_and_key() {
        let key = AesKey::from_bytes([7; 16]);
        let sealed = seal_rtsp(&key, 5, Origin::Client, b"OPTIONS x RTSP/1.0\r\n\r\n");
        assert_eq!(&sealed[0..4], &(0x8000_0000u32 | 22).to_be_bytes());
        assert_eq!(&sealed[4..8], &5u32.to_be_bytes());
        assert_eq!(open_rtsp(&key, Origin::Client, &sealed).unwrap(), (5, b"OPTIONS x RTSP/1.0\r\n\r\n".to_vec()));
        assert!(open_rtsp(&key, Origin::Host, &sealed).is_err());
        assert!(open_rtsp(&AesKey::from_bytes([8; 16]), Origin::Client, &sealed).is_err());
    }
}
