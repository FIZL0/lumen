//! The Stream's control stream over ENet (docs/protocol.md section 6).
//!
//! The Client connects one ENet peer with 48 channels to the control port from the RTSP SETUP, passing the
//! `X-SS-Connect-Data` value, then sends START A and START B. While the Stream runs it sends a periodic ping
//! every 100 ms (reliable, so ENet keeps its round-trip time fresh; the Host ends a Stream that goes quiet), the
//! per-frame FEC status the video receiver reports (the Host's loss feedback), IDR and reference-invalidation
//! requests, and input packets. The Host sends the termination message when it ends the Stream.
//!
//! Every message is sealed with AES-128-GCM under the Stream's key (control v2, required for Hosts at
//! 7.1.431 and newer); lumen refuses a Host that does not offer it (see [`crate::rtsp::negotiate_encryption`]).
//!
//! ENet itself is [`rusty_enet`], a pure-Rust port of ENet 1.3.17, the version the Host's ENet is built from.
//! It runs on a thread of its own ([`ControlStream`]), driven by a short polling loop.

use std::net::{SocketAddr, UdpSocket};
use std::sync::atomic::Ordering;
use std::sync::mpsc as std_mpsc;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use aes_gcm::aead::AeadInPlace;
use aes_gcm::{Aes128Gcm, Nonce, Tag};
use lumen_crypto::AesKey;
use rusty_enet::{Event, Host, HostSettings, Packet, Socket};
use tokio::sync::{mpsc, oneshot};

use crate::ack_watch::{AckSocket, AckWatch};
use crate::link_gap::LinkGap;
use crate::link_watch::{HOST_MAY_DROP, HOST_SILENT, LinkState, LinkWatch};
use crate::resend::ResendSocket;
use crate::rtsp::{Origin, gcm, gcm_iv};

/// ENet channels the Client opens (`CTRL_CHANNEL_COUNT`).
pub const CHANNEL_COUNT: usize = 0x30;
/// How long the ENet connect may take.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// How often the Client sends the periodic ping.
pub const PING_INTERVAL: Duration = Duration::from_millis(100);
/// ENet peer timeout: the Stream is over when the Host has not answered for this long.
pub const PEER_TIMEOUT: Duration = Duration::from_secs(10);
/// How long the ENet thread sleeps between polls.
const POLL_INTERVAL: Duration = Duration::from_millis(1);
/// How long a disconnect waits for the Host's acknowledgement before the thread ends anyway.
const DISCONNECT_WAIT: Duration = Duration::from_millis(500);

/// ENet channels (`CTRL_CHANNEL_*`).
pub mod channel {
    pub const GENERIC: u8 = 0x00;
    /// IDR and reference-invalidation requests (after a gap in the link: see [`crate::link_gap`]).
    pub const URGENT: u8 = 0x01;
    pub const KEYBOARD: u8 = 0x02;
    pub const MOUSE: u8 = 0x03;
    pub const PEN: u8 = 0x04;
    pub const TOUCH: u8 = 0x05;
}

/// Control message types for Hosts at 7.1.431 and newer (section 6.3).
pub mod message_type {
    /// The encrypted envelope (and an invalid type inside one).
    pub const ENCRYPTED: u16 = 0x0001;
    /// The encrypted envelope with a 32-bit length.
    pub const ENCRYPTED_JUMBO: u16 = 0x0002;
    pub const START_A: u16 = 0x0305;
    pub const START_B: u16 = 0x0307;
    pub const PERIODIC_PING: u16 = 0x0200;
    pub const LOSS_STATS: u16 = 0x0201;
    pub const FRAME_FEC_STATUS: u16 = 0x5502;
    pub const REQUEST_IDR: u16 = 0x0302;
    pub const INVALIDATE_REFERENCE_FRAMES: u16 = 0x0301;
    pub const LTR_FRAME_ACK: u16 = 0x0350;
    pub const INPUT: u16 = 0x0206;
    pub const TERMINATION: u16 = 0x0109;
    pub const HDR_MODE: u16 = 0x010e;
}

/// Why the control stream failed.
#[derive(Debug, thiserror::Error)]
pub enum ControlError {
    #[error("control stream socket: {0}")]
    Io(#[from] std::io::Error),
    #[error("could not start ENet: {0}")]
    Enet(String),
    #[error("the Host did not accept the control connection within {0:?}")]
    ConnectTimeout(Duration),
    #[error("the Host refused the control connection")]
    Refused,
    #[error("a control message is malformed: {0}")]
    Malformed(&'static str),
    #[error("a control message did not decrypt (wrong key or damaged)")]
    Decrypt,
    #[error("the control stream has ended")]
    Closed,
}

// ---------------------------------------------------------------------------------------------------------------
// Messages

/// Seals Client messages and opens Host messages (section 6.2).
pub struct ControlCipher {
    gcm: Aes128Gcm,
    /// Sequence number of the next Client message; starts at 0.
    send_seq: u32,
}

impl ControlCipher {
    pub fn new(key: &AesKey) -> Self {
        ControlCipher { gcm: gcm(key), send_seq: 0 }
    }

    /// The whole ENet packet for a message: the envelope, its sequence number and tag, then the sealed
    /// `type, length, payload` (or `type, payload` in the jumbo form for payloads over 64 KiB).
    pub fn seal(&mut self, msg_type: u16, payload: &[u8]) -> Vec<u8> {
        let seq = self.send_seq;
        self.send_seq = self.send_seq.wrapping_add(1);
        let jumbo = 4 + 16 + 4 + payload.len() > 0xFFFF;
        let mut inner = Vec::with_capacity(4 + payload.len());
        inner.extend_from_slice(&msg_type.to_le_bytes());
        if !jumbo {
            inner.extend_from_slice(&(payload.len() as u16).to_le_bytes());
        }
        inner.extend_from_slice(payload);
        let iv = gcm_iv(seq, Origin::Client, b'C');
        let tag = self
            .gcm
            .encrypt_in_place_detached(Nonce::from_slice(&iv), &[], &mut inner)
            .expect("AES-GCM sealing cannot fail for control-sized messages");
        let mut out = Vec::with_capacity(8 + 4 + 16 + inner.len());
        let length = 4 + 16 + inner.len();
        if jumbo {
            out.extend_from_slice(&message_type::ENCRYPTED_JUMBO.to_le_bytes());
            out.extend_from_slice(&(length as u32).to_le_bytes());
        } else {
            out.extend_from_slice(&message_type::ENCRYPTED.to_le_bytes());
            out.extend_from_slice(&(length as u16).to_le_bytes());
        }
        out.extend_from_slice(&seq.to_le_bytes());
        out.extend_from_slice(&tag);
        out.extend_from_slice(&inner);
        out
    }

    /// Open a message from the Host: its type and payload. Messages the Host sent unencrypted are refused, as
    /// is the invalid type `0x0001` inside an envelope.
    pub fn open(&self, packet: &[u8]) -> Result<(u16, Vec<u8>), ControlError> {
        self.open_from(packet, Origin::Host)
    }

    /// As [`ControlCipher::open`], for a message the Client sealed: what a Fake Host reads.
    pub fn open_from_client(&self, packet: &[u8]) -> Result<(u16, Vec<u8>), ControlError> {
        self.open_from(packet, Origin::Client)
    }

    fn open_from(&self, packet: &[u8], origin: Origin) -> Result<(u16, Vec<u8>), ControlError> {
        if packet.len() < 2 {
            return Err(ControlError::Malformed("runt packet"));
        }
        let marker = u16::from_le_bytes([packet[0], packet[1]]);
        let (jumbo, length, rest) = match marker {
            message_type::ENCRYPTED if packet.len() >= 4 => {
                (false, u16::from_le_bytes([packet[2], packet[3]]) as usize, &packet[4..])
            }
            message_type::ENCRYPTED_JUMBO if packet.len() >= 6 => {
                (true, u32::from_le_bytes(packet[2..6].try_into().unwrap()) as usize, &packet[6..])
            }
            message_type::ENCRYPTED | message_type::ENCRYPTED_JUMBO => {
                return Err(ControlError::Malformed("runt envelope"));
            }
            _ => return Err(ControlError::Malformed("unencrypted message on an encrypted control stream")),
        };
        let inner_header = if jumbo { 2 } else { 4 };
        if length != rest.len() || length < 4 + 16 + inner_header {
            return Err(ControlError::Malformed("envelope length does not match"));
        }
        let seq = u32::from_le_bytes(rest[0..4].try_into().unwrap());
        let mut inner = rest[20..].to_vec();
        let iv = gcm_iv(seq, origin, b'C');
        self.gcm
            .decrypt_in_place_detached(Nonce::from_slice(&iv), &[], &mut inner, Tag::from_slice(&rest[4..20]))
            .map_err(|_| ControlError::Decrypt)?;
        let msg_type = u16::from_le_bytes([inner[0], inner[1]]);
        if msg_type == message_type::ENCRYPTED {
            return Err(ControlError::Malformed("encrypted envelope inside an envelope"));
        }
        let payload = if jumbo {
            inner[2..].to_vec()
        } else {
            let len = u16::from_le_bytes([inner[2], inner[3]]) as usize;
            if 4 + len > inner.len() {
                return Err(ControlError::Malformed("payload length runs past the message"));
            }
            inner[4..4 + len].to_vec()
        };
        Ok((msg_type, payload))
    }
}

/// Why the Host ended the Stream (the termination message, section 6.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerminationReason {
    /// The Host closed the Stream on purpose after video had flowed (the app quit, the person ended it).
    Graceful,
    /// The Host closed the Stream before any frame arrived: probably an error on the Host.
    EndedBeforeVideo,
    /// The Host's encoder could not convert a frame.
    FrameConversionFailed,
    /// The Host would not capture protected content.
    ProtectedContent,
    /// Any other code the Host gave (an HRESULT, or the short 16-bit reason).
    Other(u32),
}

impl TerminationReason {
    /// Read a termination payload: the extended form is a big-endian u32 code, the short form a little-endian
    /// u16. `video_seen` tells a graceful end from one before any frame.
    pub fn parse(payload: &[u8], video_seen: bool) -> TerminationReason {
        let closed = if video_seen { TerminationReason::Graceful } else { TerminationReason::EndedBeforeVideo };
        if payload.len() >= 4 {
            match u32::from_be_bytes(payload[0..4].try_into().unwrap()) {
                0x8003_0023 => closed,
                0x800e_9403 => TerminationReason::FrameConversionFailed,
                0x800e_9302 => TerminationReason::ProtectedContent,
                code => TerminationReason::Other(code),
            }
        } else if payload.len() >= 2 {
            match u16::from_le_bytes([payload[0], payload[1]]) {
                0x0100 => closed,
                reason => TerminationReason::Other(reason as u32),
            }
        } else {
            TerminationReason::Other(0)
        }
    }
}

/// What the video receiver saw of one frame, sent to the Host so it can tune its FEC (`SS_FRAME_FEC_STATUS`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameFecStatus {
    pub frame_index: u32,
    pub highest_received_sequence: u16,
    pub next_contiguous_sequence: u16,
    pub missing_before_highest: u16,
    pub total_data_shards: u16,
    pub total_parity_shards: u16,
    pub received_data_shards: u16,
    pub received_parity_shards: u16,
    pub fec_percentage: u8,
    pub block_index: u8,
    pub block_count: u8,
}

impl FrameFecStatus {
    /// The 21-byte payload, big-endian fields.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(21);
        b.extend_from_slice(&self.frame_index.to_be_bytes());
        for v in [
            self.highest_received_sequence,
            self.next_contiguous_sequence,
            self.missing_before_highest,
            self.total_data_shards,
            self.total_parity_shards,
            self.received_data_shards,
            self.received_parity_shards,
        ] {
            b.extend_from_slice(&v.to_be_bytes());
        }
        b.extend_from_slice(&[self.fec_percentage, self.block_index, self.block_count]);
        b
    }
}

/// The IDR request's payload.
const IDR_PAYLOAD: [u8; 2] = [0, 0];

/// The periodic ping payload: `u32 4` (its length), `u32 0`.
pub fn periodic_ping_payload() -> [u8; 8] {
    let mut p = [0u8; 8];
    p[0..4].copy_from_slice(&4u32.to_le_bytes());
    p
}

/// The reference-invalidation request for frames `first..=last` (`SS_RFI_REQUEST`).
pub fn invalidate_references_payload(first: u32, last: u32) -> [u8; 24] {
    let mut p = [0u8; 24];
    p[0..4].copy_from_slice(&first.to_le_bytes());
    p[8..12].copy_from_slice(&last.to_le_bytes());
    p
}

// ---------------------------------------------------------------------------------------------------------------
// The running control stream

/// Where and how to connect.
#[derive(Clone)]
pub struct ControlConfig {
    /// The Host's address with the control port from the RTSP SETUP.
    pub addr: SocketAddr,
    /// `X-SS-Connect-Data` from the RTSP SETUP (0 when the Host gave none).
    pub connect_data: u32,
    /// The Stream's key.
    pub key: AesKey,
}

/// What the control stream tells the Client.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ControlEvent {
    /// The Host ended the Stream.
    Terminated(TerminationReason),
    /// The ENet peer went away without a termination message (the Host timed out or disconnected): treat it
    /// like a termination.
    Disconnected,
    /// The Host has stopped answering ([`crate::link_watch`]): after lumen did not run for `stalled` (starved of
    /// CPU, `stalled` at least [`HOST_MAY_DROP`]), or while lumen ran (the link changed or broke).
    Lost { stalled: Duration },
    /// Any other message from the Host, opened.
    Message { msg_type: u16, payload: Vec<u8> },
}

/// Round-trip time and loss of the control link, from ENet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LinkStats {
    pub round_trip_time: Duration,
    pub round_trip_time_variance: Duration,
    /// Packet loss as ENet counts it, out of 65536.
    pub packet_loss: u32,
    /// When the Host last left lumen's packets unacknowledged for [`crate::ack_watch::GAP`] or more: `None` when never.
    pub last_gap: Option<Instant>,
}

enum Command {
    Send { channel: u8, msg_type: u16, payload: Vec<u8>, reliable: bool },
    VideoSeen,
    Disconnect,
}

/// A connected control stream. Its ENet runs on a thread of its own; dropping this disconnects and stops it.
pub struct ControlStream {
    commands: std_mpsc::Sender<Command>,
    events: mpsc::UnboundedReceiver<ControlEvent>,
    stats: Arc<Mutex<LinkStats>>,
    thread: Option<JoinHandle<()>>,
}

impl ControlStream {
    /// Connect to the Host's control port, send START A and START B, then keep pinging every
    /// [`PING_INTERVAL`] until the Stream ends.
    pub async fn connect(config: ControlConfig) -> Result<ControlStream, ControlError> {
        let bind: SocketAddr =
            if config.addr.is_ipv4() { "0.0.0.0:0".parse().unwrap() } else { "[::]:0".parse().unwrap() };
        let socket = UdpSocket::bind(bind)?;
        let (commands, command_rx) = std_mpsc::channel();
        let (event_tx, events) = mpsc::unbounded_channel();
        let (ready_tx, ready_rx) = oneshot::channel();
        let stats = Arc::new(Mutex::new(LinkStats::default()));
        let thread_stats = stats.clone();
        let thread = std::thread::Builder::new()
            .name("lumen-control".into())
            .spawn(move || run(socket, config, command_rx, event_tx, ready_tx, thread_stats))?;
        match ready_rx.await {
            Ok(Ok(())) => Ok(ControlStream { commands, events, stats, thread: Some(thread) }),
            Ok(Err(e)) => {
                let _ = thread.join();
                Err(e)
            }
            Err(_) => {
                let _ = thread.join();
                Err(ControlError::Closed)
            }
        }
    }

    fn command(&self, command: Command) -> Result<(), ControlError> {
        self.commands.send(command).map_err(|_| ControlError::Closed)
    }

    /// Send any control message, sealed.
    pub fn send(&self, channel: u8, msg_type: u16, payload: Vec<u8>, reliable: bool) -> Result<(), ControlError> {
        self.command(Command::Send { channel, msg_type, payload, reliable })
    }

    /// Ask the Host for an IDR frame (after loss the decoder cannot recover from).
    pub fn request_idr(&self) -> Result<(), ControlError> {
        self.send(channel::URGENT, message_type::REQUEST_IDR, IDR_PAYLOAD.to_vec(), true)
    }

    /// Ask the Host to stop referencing frames `first..=last` (only when the Host offers it).
    pub fn invalidate_reference_frames(&self, first: u32, last: u32) -> Result<(), ControlError> {
        let payload = invalidate_references_payload(first, last).to_vec();
        self.send(channel::URGENT, message_type::INVALIDATE_REFERENCE_FRAMES, payload, true)
    }

    /// Report one frame's FEC status (unsequenced: a lost report does not matter).
    pub fn report_frame_fec(&self, status: &FrameFecStatus) -> Result<(), ControlError> {
        self.send(channel::GENERIC, message_type::FRAME_FEC_STATUS, status.to_bytes(), false)
    }

    /// Send an input packet (section 8) on its channel; high-rate moves go unreliable.
    pub fn send_input(&self, channel: u8, packet: Vec<u8>, reliable: bool) -> Result<(), ControlError> {
        self.send(channel, message_type::INPUT, packet, reliable)
    }

    /// Tell the control stream video has arrived, so a later termination counts as graceful.
    pub fn video_seen(&self) {
        let _ = self.command(Command::VideoSeen);
    }

    /// The next event from the Host; `None` once the control stream has stopped.
    pub async fn next_event(&mut self) -> Option<ControlEvent> {
        self.events.recv().await
    }

    /// The latest round-trip time and loss.
    pub fn stats(&self) -> LinkStats {
        *self.stats.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Disconnect from the Host and wait for the ENet thread to end.
    pub fn disconnect(mut self) {
        self.stop();
    }

    fn stop(&mut self) {
        let _ = self.commands.send(Command::Disconnect);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for ControlStream {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Packet flavour for a message.
fn packet(data: Vec<u8>, reliable: bool) -> Packet {
    if reliable { Packet::reliable(data) } else { Packet::unreliable_unsequenced(data) }
}

/// Whether a socket error says that a datagram did not get to the Host, not that the socket itself failed.
/// Windows reports a closed port as `ConnectionReset` on a later receive, where other systems say nothing (B101).
/// The other kinds are how every OS refuses a send while the link is down or changing (B104).
fn is_link_error(e: &std::io::Error) -> bool {
    use std::io::ErrorKind::*;
    matches!(e.kind(), ConnectionReset | NetworkUnreachable | HostUnreachable | NetworkDown | AddrNotAvailable)
}

/// The ENet thread: connect, start, then serve commands and events until the Stream ends.
fn run<S: Socket<Address = SocketAddr, Error = std::io::Error>>(
    socket: S,
    config: ControlConfig,
    commands: std_mpsc::Receiver<Command>,
    events: mpsc::UnboundedSender<ControlEvent>,
    ready: oneshot::Sender<Result<(), ControlError>>,
    stats: Arc<Mutex<LinkStats>>,
) {
    let settings = HostSettings { peer_limit: 1, channel_limit: CHANNEL_COUNT, ..Default::default() };
    let (socket, acknowledged) = AckSocket::new(ResendSocket::new(socket));
    let mut host = match Host::new(socket, settings) {
        Ok(host) => host,
        Err(e) => {
            let _ = ready.send(Err(ControlError::Enet(format!("{e:?}"))));
            return;
        }
    };
    let peer_id = match host.connect(config.addr, CHANNEL_COUNT, config.connect_data) {
        Ok(peer) => {
            let ms = PEER_TIMEOUT.as_millis() as u32;
            peer.set_timeout(2, ms, ms);
            peer.id()
        }
        Err(e) => {
            let _ = ready.send(Err(ControlError::Enet(format!("{e:?}"))));
            return;
        }
    };
    let mut cipher = ControlCipher::new(&config.key);

    // Connect.
    let deadline = Instant::now() + CONNECT_TIMEOUT;
    loop {
        match host.service() {
            Ok(Some(Event::Connect { .. })) => break,
            Ok(Some(Event::Disconnect { .. })) => {
                let _ = ready.send(Err(ControlError::Refused));
                return;
            }
            Ok(Some(Event::Receive { .. })) => {}
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = ready.send(Err(ControlError::ConnectTimeout(CONNECT_TIMEOUT)));
                    return;
                }
                std::thread::sleep(POLL_INTERVAL);
            }
            Err(e) => {
                let _ = ready.send(Err(ControlError::Io(e)));
                return;
            }
        }
    }

    // START A then START B, reliable on one channel: ENet delivers them in order.
    let peer = host.peer_mut(peer_id);
    let start_a = cipher.seal(message_type::START_A, &[0, 0]);
    let start_b = cipher.seal(message_type::START_B, &[0]);
    let started = peer.send(channel::GENERIC, &Packet::reliable(start_a)).is_ok()
        && peer.send(channel::GENERIC, &Packet::reliable(start_b)).is_ok();
    host.flush();
    if !started {
        let _ = ready.send(Err(ControlError::Enet("could not queue START A/B".into())));
        return;
    }
    tracing::debug!("control stream connected");
    if ready.send(Ok(())).is_err() {
        host.peer_mut(peer_id).disconnect_now(0);
        return;
    }

    let mut video_seen = false;
    let mut next_ping = Instant::now();
    let mut disconnecting: Option<Instant> = None;
    let mut watch = LinkWatch::new(Instant::now());
    let mut link_gap = LinkGap::new(Instant::now());
    let mut ack_watch = AckWatch::new(Instant::now());
    loop {
        // A stretch where this thread did not run, and whether the Host is still there after it.
        let now = Instant::now();
        match watch.poll(now) {
            LinkState::Fine => {}
            LinkState::Stalled(gap) => {
                tracing::warn!(seconds = gap.as_secs_f32(), "the control stream was not served (lumen got no CPU time)");
            }
            LinkState::Lost { stalled } if disconnecting.is_none() => {
                if stalled >= HOST_MAY_DROP {
                    tracing::warn!(
                        stalled_seconds = stalled.as_secs_f32(),
                        "the Host stopped answering after lumen got no CPU time: the Stream is lost"
                    );
                } else {
                    tracing::warn!(
                        silent_seconds = HOST_SILENT.as_secs_f32(),
                        "the Host stopped answering (it restarted, or the network changed or broke): the Stream is lost"
                    );
                }
                let _ = events.send(ControlEvent::Lost { stalled });
                host.peer_mut(peer_id).disconnect_now(0);
                return;
            }
            LinkState::Lost { .. } => {}
        }
        let data_before = host.get_peer(peer_id).map_or(0, |p| p.incoming_data_total());

        // Commands from the Client.
        loop {
            match commands.try_recv() {
                Ok(Command::Send { channel, msg_type, payload, reliable }) => {
                    if disconnecting.is_none() {
                        let channel = if channel == channel::URGENT { link_gap.channel() } else { channel };
                        if msg_type == message_type::REQUEST_IDR {
                            link_gap.requested(now);
                        }
                        let data = cipher.seal(msg_type, &payload);
                        if host.peer_mut(peer_id).send(channel, &packet(data, reliable)).is_err() {
                            tracing::debug!(msg_type, "control message not queued");
                        }
                    }
                }
                Ok(Command::VideoSeen) => video_seen = true,
                Ok(Command::Disconnect) | Err(std_mpsc::TryRecvError::Disconnected) => {
                    if disconnecting.is_none() {
                        host.peer_mut(peer_id).disconnect(0);
                        disconnecting = Some(Instant::now());
                    }
                    break;
                }
                Err(std_mpsc::TryRecvError::Empty) => break,
            }
        }

        // The periodic ping.
        if disconnecting.is_none() && Instant::now() >= next_ping {
            next_ping += PING_INTERVAL;
            if next_ping < Instant::now() {
                next_ping = Instant::now() + PING_INTERVAL;
            }
            let data = cipher.seal(message_type::PERIODIC_PING, &periodic_ping_payload());
            let _ = host.peer_mut(peer_id).send(channel::GENERIC, &Packet::reliable(data));
        }

        // ENet events.
        let mut idle = true;
        loop {
            match host.service() {
                Ok(Some(event)) => {
                    idle = false;
                    match event {
                        Event::Receive { packet, .. } => match cipher.open(packet.data()) {
                            Ok((message_type::TERMINATION, payload)) => {
                                let reason = TerminationReason::parse(&payload, video_seen);
                                tracing::info!(?reason, "the Host ended the Stream");
                                let _ = events.send(ControlEvent::Terminated(reason));
                            }
                            Ok((msg_type, payload)) => {
                                let _ = events.send(ControlEvent::Message { msg_type, payload });
                            }
                            Err(e) => tracing::debug!(error = %e, "control message dropped"),
                        },
                        Event::Disconnect { .. } => {
                            if disconnecting.is_none() {
                                let _ = events.send(ControlEvent::Disconnected);
                            }
                            return;
                        }
                        Event::Connect { .. } => {}
                    }
                }
                Ok(None) => break,
                // The datagram is lost, as on a silent link: `watch` says when the Host has been gone too long.
                Err(e) if is_link_error(&e) => {
                    tracing::debug!(error = %e, "a control datagram did not get to the Host");
                    break;
                }
                Err(e) => {
                    tracing::warn!(error = %e, "control stream socket failed");
                    let _ = events.send(ControlEvent::Disconnected);
                    return;
                }
            }
        }

        // ENet counts the bytes it gets from the Host and sets the count back to 0 every second.
        let data_after = host.get_peer(peer_id).map_or(0, |p| p.incoming_data_total());
        let heard = data_after > data_before || (data_after < data_before && data_after > 0);
        watch.heard(heard, now);
        if acknowledged.swap(false, Ordering::Relaxed) {
            ack_watch.acknowledged(now);
        }
        if heard && link_gap.heard(now) && disconnecting.is_none() {
            tracing::debug!("the link is back after a gap: asking for an IDR frame again");
            let data = cipher.seal(message_type::REQUEST_IDR, &IDR_PAYLOAD);
            let _ = host.peer_mut(peer_id).send(link_gap.channel(), &Packet::reliable(data));
        }

        if let Some(peer) = host.get_peer(peer_id) {
            let mut s = stats.lock().unwrap_or_else(|e| e.into_inner());
            *s = LinkStats {
                round_trip_time: peer.round_trip_time(),
                round_trip_time_variance: peer.round_trip_time_variance(),
                packet_loss: peer.packet_loss(),
                last_gap: ack_watch.last_gap(now),
            };
        }

        if let Some(since) = disconnecting
            && since.elapsed() >= DISCONNECT_WAIT
        {
            host.peer_mut(peer_id).disconnect_now(0);
            return;
        }
        if idle {
            std::thread::sleep(POLL_INTERVAL);
        }
    }
}

#[cfg(test)]
#[path = "control_refused_port_tests.rs"]
mod refused_port_tests;

#[cfg(test)]
mod tests {
    use super::*;

    /// Seal like the Host does, written out by hand from section 6.2.
    fn host_seal(key: &AesKey, seq: u32, msg_type: u16, payload: &[u8]) -> Vec<u8> {
        let mut inner = msg_type.to_le_bytes().to_vec();
        inner.extend_from_slice(&(payload.len() as u16).to_le_bytes());
        inner.extend_from_slice(payload);
        let mut iv = [0u8; 12];
        iv[..4].copy_from_slice(&seq.to_le_bytes());
        iv[10] = b'H';
        iv[11] = b'C';
        let tag = gcm(key).encrypt_in_place_detached(Nonce::from_slice(&iv), &[], &mut inner).unwrap();
        let mut out = 1u16.to_le_bytes().to_vec();
        out.extend_from_slice(&((20 + inner.len()) as u16).to_le_bytes());
        out.extend_from_slice(&seq.to_le_bytes());
        out.extend_from_slice(&tag);
        out.extend_from_slice(&inner);
        out
    }

    #[test]
    fn client_messages_have_the_v2_envelope() {
        let key = AesKey::from_bytes([3; 16]);
        let mut cipher = ControlCipher::new(&key);
        let first = cipher.seal(message_type::START_A, &[0, 0]);
        let second = cipher.seal(message_type::START_B, &[0]);
        assert_eq!(&first[0..2], &[1, 0]);
        assert_eq!(u16::from_le_bytes([first[2], first[3]]) as usize, first.len() - 4);
        assert_eq!(&first[4..8], &0u32.to_le_bytes());
        assert_eq!(&second[4..8], &1u32.to_le_bytes());
        // Decrypt by hand with the Client IV.
        let mut inner = first[24..].to_vec();
        let mut iv = [0u8; 12];
        iv[10] = b'C';
        iv[11] = b'C';
        gcm(&key)
            .decrypt_in_place_detached(Nonce::from_slice(&iv), &[], &mut inner, Tag::from_slice(&first[8..24]))
            .unwrap();
        assert_eq!(inner, [0x05, 0x03, 2, 0, 0, 0]);
    }

    #[test]
    fn host_messages_open() {
        let key = AesKey::from_bytes([3; 16]);
        let cipher = ControlCipher::new(&key);
        let sealed = host_seal(&key, 9, message_type::TERMINATION, &0x8003_0023u32.to_be_bytes());
        let (t, p) = cipher.open(&sealed).unwrap();
        assert_eq!(t, message_type::TERMINATION);
        assert_eq!(TerminationReason::parse(&p, true), TerminationReason::Graceful);
        // Client-sealed messages do not open as Host messages.
        let mut client = ControlCipher::new(&key);
        assert!(matches!(cipher.open(&client.seal(0x0200, &[1])), Err(ControlError::Decrypt)));
        // Plain messages are refused.
        assert!(cipher.open(&[0x09, 0x01, 0, 0]).is_err());
        let mut bad = sealed.clone();
        *bad.last_mut().unwrap() ^= 1;
        assert!(matches!(cipher.open(&bad), Err(ControlError::Decrypt)));
    }

    #[test]
    fn jumbo_messages_drop_the_inner_length() {
        let key = AesKey::from_bytes([1; 16]);
        let mut cipher = ControlCipher::new(&key);
        let payload = vec![0xAB; 70_000];
        let sealed = cipher.seal(0x3001, &payload);
        assert_eq!(&sealed[0..2], &[2, 0]);
        assert_eq!(u32::from_le_bytes(sealed[2..6].try_into().unwrap()) as usize, sealed.len() - 6);
        assert_eq!(sealed.len(), 6 + 4 + 16 + 2 + payload.len());
    }

    #[test]
    fn termination_reasons() {
        let p = |c: u32| c.to_be_bytes();
        assert_eq!(TerminationReason::parse(&p(0x8003_0023), false), TerminationReason::EndedBeforeVideo);
        assert_eq!(TerminationReason::parse(&p(0x800e_9403), true), TerminationReason::FrameConversionFailed);
        assert_eq!(TerminationReason::parse(&p(0x800e_9302), true), TerminationReason::ProtectedContent);
        assert_eq!(TerminationReason::parse(&p(0x1234_5678), true), TerminationReason::Other(0x1234_5678));
        assert_eq!(TerminationReason::parse(&[0x00, 0x01], true), TerminationReason::Graceful);
        assert_eq!(TerminationReason::parse(&[0x07, 0x00], true), TerminationReason::Other(7));
    }

    #[test]
    fn payload_layouts() {
        assert_eq!(periodic_ping_payload(), [4, 0, 0, 0, 0, 0, 0, 0]);
        let rfi = invalidate_references_payload(10, 12);
        assert_eq!(&rfi[0..4], &10u32.to_le_bytes());
        assert_eq!(&rfi[8..12], &12u32.to_le_bytes());
        let fec =
            FrameFecStatus { frame_index: 0x01020304, total_data_shards: 5, block_count: 1, ..Default::default() };
        let b = fec.to_bytes();
        assert_eq!(b.len(), 21);
        assert_eq!(&b[0..4], &[1, 2, 3, 4]);
        assert_eq!(&b[10..12], &[0, 5]);
        assert_eq!(b[20], 1);
    }
}
