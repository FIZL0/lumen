//! The Stream's video: RTP packets from the Host, put back together into whole encoded frames.
//!
//! The Host (Sunshine, Apollo) cuts each encoded frame into fixed-size UDP packets. Every packet starts with
//! a 12-byte RTP header, 4 reserved bytes and a 16-byte video header (packet and frame index, flags and FEC
//! info, little-endian), then the payload. The first payload of a frame starts with an 8-byte frame header
//! (frame type, the Host's processing latency and the length of the last packet's payload). A frame is sent as
//! 1 to 4 FEC blocks, each followed by its Reed-Solomon parity packets ([`crate::fec`]).
//!
//! [`VideoDepacketizer`] takes packets in any order, rebuilds lost packets from parity where it can and emits
//! each whole frame as a [`VideoEvent::Frame`]. When a frame cannot be rebuilt it emits
//! [`VideoEvent::RequestIdr`], again every [`IDR_ASK_AGAIN`], and drops frames until the Host sends a new IDR frame,
//! since later frames refer to the lost one. Decoding happens elsewhere. [`receive_video`] runs it over a UDP socket.
//!
//! With video encryption on, the Host builds each packet (data and parity) as above, then seals it on its own
//! with AES-128-GCM under the Stream key, behind a 32-byte header: the IV it chose, the frame number in clear
//! and the tag. [`VideoDepacketizer::encrypted`] opens each packet first, so FEC works on the plain packets.

use std::time::{Duration, Instant};

use tokio::net::UdpSocket;
use tokio::sync::mpsc;

use aes_gcm::aead::AeadInPlace;
use aes_gcm::{Aes128Gcm, Nonce, Tag};
use lumen_crypto::AesKey;

use crate::fec::ReedSolomon;
use crate::media_socket::unless_refused;
use crate::rtsp::gcm;

/// Bytes in front of each encrypted video packet: the 12-byte IV, the frame number (u32 LE, in clear) and the
/// 16-byte GCM tag. The same as [`crate::rtsp::ENCRYPTED_VIDEO_HEADER_LEN`].
pub const ENCRYPTED_HEADER_LEN: usize = 32;

/// Bytes of the RTP header.
pub const RTP_HEADER_LEN: usize = 12;
/// The Host reserves this much room for the RTP header in each packet (12 bytes plus a 4-byte extension).
pub const MAX_RTP_HEADER_LEN: usize = 16;
/// Bytes of the video header after the RTP header and its extension.
pub const VIDEO_HEADER_LEN: usize = 16;
/// Everything before a video packet's payload.
pub const VIDEO_PACKET_PREFIX_LEN: usize = MAX_RTP_HEADER_LEN + VIDEO_HEADER_LEN;
/// Bytes of the frame header at the start of each frame's payload.
pub const FRAME_HEADER_LEN: usize = 8;
/// A frame is sent in at most this many FEC blocks.
pub const MAX_FEC_BLOCKS: usize = 4;

/// RTP header bit: a 4-byte header extension follows.
pub const RTP_FLAG_EXTENSION: u8 = 0x10;
/// Video header flag: the packet carries picture data.
pub const FLAG_CONTAINS_PIC_DATA: u8 = 0x1;
/// Video header flag: last data packet of an FEC block.
pub const FLAG_EOF: u8 = 0x2;
/// Video header flag: first data packet of an FEC block.
pub const FLAG_SOF: u8 = 0x4;

/// The parsed headers of one video packet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VideoPacketHeader {
    /// RTP header byte (version and flags).
    pub rtp_flags: u8,
    pub sequence: u16,
    /// 90 kHz RTP timestamp of the frame.
    pub timestamp: u32,
    pub ssrc: u32,
    pub stream_packet_index: u32,
    pub frame_index: u32,
    pub flags: u8,
    pub extra_flags: u8,
    pub multi_fec_flags: u8,
    pub multi_fec_blocks: u8,
    pub fec_info: u32,
}

impl VideoPacketHeader {
    /// Reads the headers of `packet`; `None` when it is too short to hold them.
    pub fn parse(packet: &[u8]) -> Option<(Self, usize)> {
        if packet.len() < RTP_HEADER_LEN {
            return None;
        }
        let rtp_flags = packet[0];
        let at = if rtp_flags & RTP_FLAG_EXTENSION != 0 {
            MAX_RTP_HEADER_LEN
        } else {
            RTP_HEADER_LEN
        };
        let v = packet.get(at..at + VIDEO_HEADER_LEN)?;
        let le32 = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        let header = Self {
            rtp_flags,
            sequence: u16::from_be_bytes([packet[2], packet[3]]),
            timestamp: u32::from_be_bytes([packet[4], packet[5], packet[6], packet[7]]),
            ssrc: u32::from_be_bytes([packet[8], packet[9], packet[10], packet[11]]),
            stream_packet_index: le32(&v[0..4]),
            frame_index: le32(&v[4..8]),
            flags: v[8],
            extra_flags: v[9],
            multi_fec_flags: v[10],
            multi_fec_blocks: v[11],
            fec_info: le32(&v[12..16]),
        };
        Some((header, at + VIDEO_HEADER_LEN))
    }

    /// The packet's place in its FEC block: data packets first, then parity.
    pub fn fec_index(&self) -> usize {
        ((self.fec_info >> 12) & 0x3FF) as usize
    }

    /// Data packets in this FEC block.
    pub fn data_shards(&self) -> usize {
        (self.fec_info >> 22) as usize
    }

    /// Parity as a percentage of the data packets.
    pub fn fec_percentage(&self) -> usize {
        ((self.fec_info >> 4) & 0xFF) as usize
    }

    /// Parity packets in this FEC block, worked out from the data count and percentage as the Host does.
    pub fn parity_shards(&self) -> usize {
        (self.data_shards() * self.fec_percentage()).div_ceil(100)
    }

    /// Which FEC block of the frame this is (0-based).
    pub fn block_index(&self) -> usize {
        ((self.multi_fec_blocks >> 4) & 0x3) as usize
    }

    /// Index of the frame's last FEC block.
    pub fn last_block_index(&self) -> usize {
        ((self.multi_fec_blocks >> 6) & 0x3) as usize
    }
}

/// What kind of frame the Host says it sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameKind {
    /// A predicted frame.
    Predicted,
    /// A key frame: decodes on its own.
    Idr,
    /// A predicted frame with intra-refresh blocks.
    IntraRefresh,
    /// A predicted frame sent after reference frames were invalidated.
    AfterInvalidation,
    /// A type this client does not know.
    Other(u8),
}

impl FrameKind {
    fn from_byte(b: u8) -> Self {
        match b {
            1 => Self::Predicted,
            2 => Self::Idr,
            4 => Self::IntraRefresh,
            5 => Self::AfterInvalidation,
            b => Self::Other(b),
        }
    }
}

/// When a frame's packets arrived (were read from the socket).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Received {
    /// Its first packet.
    pub first: Instant,
    /// The packet that made it whole.
    pub complete: Instant,
}

/// One whole encoded frame, frame header removed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VideoFrame {
    /// The Host's frame number.
    pub index: u32,
    pub kind: FrameKind,
    /// 90 kHz RTP timestamp.
    pub rtp_timestamp: u32,
    /// How long the Host took to capture and encode the frame, in 0.1 ms (0 when unknown).
    pub host_latency: u16,
    /// The encoded bitstream (H.264, HEVC or AV1).
    pub data: Vec<u8>,
    /// When its packets arrived; `None` for packets given without a time ([`VideoDepacketizer::push`]).
    pub received: Option<Received>,
}

/// What the video depacketizer emits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VideoEvent {
    Frame(VideoFrame),
    /// A frame was lost beyond what FEC could rebuild: ask the Host for a new IDR frame. `lost_frame` is the
    /// newest frame known lost.
    RequestIdr {
        lost_frame: u32,
    },
}

/// The settings both ends agreed on for the video stream.
#[derive(Clone, Copy, Debug)]
pub struct VideoConfig {
    /// `packetSize` from the Stream's setup: the video header plus payload of each packet, in bytes.
    pub packet_size: usize,
}

impl VideoConfig {
    /// Bytes of each whole packet as the Host sends it (and of each FEC shard).
    pub fn shard_len(&self) -> usize {
        self.packet_size + MAX_RTP_HEADER_LEN
    }

    /// Payload bytes in each full packet.
    pub fn payload_len(&self) -> usize {
        self.packet_size - VIDEO_HEADER_LEN
    }
}

/// `a` comes before `b` in wrapping 32-bit order.
fn before32(a: u32, b: u32) -> bool {
    a.wrapping_sub(b) > u32::MAX / 2
}

/// One FEC block of the frame being received.
struct Block {
    first_sequence: u16,
    data_shards: usize,
    shards: Vec<Option<Vec<u8>>>,
    received: usize,
    /// The data packets' payloads, once the block is complete.
    payloads: Option<Vec<Vec<u8>>>,
}

impl Block {
    /// The block has enough packets: rebuild the missing data packets and return the payloads, or `None`
    /// when they cannot be rebuilt.
    fn complete(&mut self) -> Option<Vec<Vec<u8>>> {
        let data = self.data_shards;
        let parity = self.shards.len() - data;
        if self.shards[..data].iter().any(Option::is_none) {
            ReedSolomon::new(data, parity)
                .and_then(|rs| rs.reconstruct(&mut self.shards))
                .ok()?;
        }
        // Parity does not cover the rebuilt packets' FEC and RTP fields (the Host fills them in after
        // encoding), but it covers their flags: check those.
        for (i, shard) in self.shards[..data].iter().enumerate() {
            let flags = shard.as_ref()?[MAX_RTP_HEADER_LEN + 8];
            let ok = flags & !(FLAG_SOF | FLAG_EOF | FLAG_CONTAINS_PIC_DATA) == 0
                && (i != 0 || flags & FLAG_SOF != 0)
                && (i != data - 1 || flags & FLAG_EOF != 0);
            if !ok {
                return None;
            }
        }
        let shards = std::mem::take(&mut self.shards);
        Some(
            shards
                .into_iter()
                .take(data)
                .map(|s| s.unwrap_or_default().split_off(VIDEO_PACKET_PREFIX_LEN))
                .collect(),
        )
    }
}

/// The frame being received: its FEC blocks may arrive in any order.
struct PendingFrame {
    index: u32,
    last_block: usize,
    timestamp: u32,
    /// When its first packet arrived.
    first_packet: Option<Instant>,
    blocks: [Option<Block>; MAX_FEC_BLOCKS],
}

/// Puts video packets back together into frames; see the module docs.
pub struct VideoDepacketizer {
    config: VideoConfig,
    /// The next frame expected; `None` before the first packet.
    next_frame: Option<u32>,
    frame: Option<PendingFrame>,
    /// Frames are dropped until an IDR frame arrives.
    waiting_for_idr: bool,
    /// An IDR request was sent for the current wait.
    idr_requested: bool,
    /// Whole frames dropped since the last IDR request.
    dropped_while_waiting: u32,
    /// When the last IDR request was sent, when packets come with their time.
    asked_at: Option<Instant>,
    warned_oversize: bool,
    /// Video encryption is on: every packet is opened with this before anything else.
    cipher: Option<Aes128Gcm>,
    /// Packets that did not open (wrong key, damaged, or sent in clear), for one warning.
    warned_unopened: bool,
    /// When the packet being taken arrived.
    arrived: Option<Instant>,
}

/// While waiting for an IDR frame, ask again after this many dropped frames (2 s at 60 fps).
pub const IDR_REQUEST_REPEAT: u32 = 120;

/// While waiting for an IDR frame, ask again after this long, whole frames or not: on a link too slow for the
/// Stream the IDR frame is lost like the others, and the picture stands still until one arrives. On most
/// links an IDR frame comes sooner than this; one that takes longer is asked for twice, which costs one more.
pub const IDR_ASK_AGAIN: Duration = Duration::from_millis(500);

impl VideoDepacketizer {
    pub fn new(config: VideoConfig) -> Self {
        Self {
            config,
            next_frame: None,
            frame: None,
            // The Host starts every Stream with an IDR frame; nothing before it can be decoded.
            waiting_for_idr: true,
            idr_requested: false,
            dropped_while_waiting: 0,
            asked_at: None,
            warned_oversize: false,
            cipher: None,
            warned_unopened: false,
            arrived: None,
        }
    }

    /// For a Stream with video encryption on: packets are sealed with AES-128-GCM under the Stream key `key`.
    pub fn encrypted(config: VideoConfig, key: &AesKey) -> Self {
        Self {
            cipher: Some(gcm(key)),
            ..Self::new(config)
        }
    }

    /// [`VideoDepacketizer::push`] for a packet that arrived at `arrived`, so its frame says when it came.
    pub fn push_at(&mut self, packet: &[u8], arrived: Instant, out: &mut Vec<VideoEvent>) {
        self.arrived = Some(arrived);
        self.push(packet, out);
        self.arrived = None;
    }

    /// Takes one UDP packet; any frame it completes and any IDR request go to `out`.
    pub fn push(&mut self, packet: &[u8], out: &mut Vec<VideoEvent>) {
        if self.cipher.is_none() {
            return self.push_plain(packet, out);
        }
        if let Some(plain) = self.open(packet) {
            self.push_plain(&plain, out);
        }
    }

    /// Opens one encrypted packet: the plain packet, or `None` for a packet of a frame already done with (the
    /// frame number is in clear, so it is not opened at all) or one that does not open.
    fn open(&mut self, packet: &[u8]) -> Option<Vec<u8>> {
        let cipher = self.cipher.as_ref()?;
        if packet.len() <= ENCRYPTED_HEADER_LEN {
            return None;
        }
        let (header, sealed) = packet.split_at(ENCRYPTED_HEADER_LEN);
        let frame = u32::from_le_bytes([header[12], header[13], header[14], header[15]]);
        if let Some(next) = self.next_frame
            && before32(frame, next)
        {
            return None;
        }
        let mut plain = sealed.to_vec();
        let opened = cipher.decrypt_in_place_detached(
            Nonce::from_slice(&header[..12]),
            &[],
            &mut plain,
            Tag::from_slice(&header[16..32]),
        );
        if opened.is_err() {
            if !self.warned_unopened {
                self.warned_unopened = true;
                tracing::warn!(
                    len = packet.len(),
                    "video packets that do not open with the Stream key are dropped"
                );
            }
            return None;
        }
        Some(plain)
    }

    fn push_plain(&mut self, packet: &[u8], out: &mut Vec<VideoEvent>) {
        let Some((h, _)) = VideoPacketHeader::parse(packet) else {
            return;
        };
        if packet.len() > self.config.shard_len() {
            // Longer than any plain video packet: most likely encrypted video on a Stream set up without it.
            if !self.warned_oversize {
                self.warned_oversize = true;
                tracing::warn!(
                    len = packet.len(),
                    max = self.config.shard_len(),
                    "video packets longer than the packet size are dropped (encrypted video without its key?)"
                );
            }
            return;
        }
        // The Host always sends the 4-byte RTP extension; payload offsets below rely on it.
        if h.rtp_flags & RTP_FLAG_EXTENSION == 0 || h.data_shards() == 0 {
            return;
        }
        let index = h.frame_index;
        if self.waiting_for_idr
            && self.idr_requested
            && let Some(now) = self.arrived
            // A request sent while no packet came ([`Self::expire`]) counts from the next one.
            && now.saturating_duration_since(*self.asked_at.get_or_insert(now)) >= IDR_ASK_AGAIN
        {
            self.request_idr(index, out);
        }
        if let Some(next) = self.next_frame
            && before32(index, next)
        {
            return; // A frame already emitted or given up on.
        }

        if self.frame.as_ref().is_none_or(|f| f.index != index) {
            // A packet of a newer frame: the frame being received is incomplete, and any between are gone.
            // Packets may be reordered within a frame, not across frames.
            if let Some(f) = self.frame.take() {
                self.lose(f.index, out);
            }
            if let Some(next) = self.next_frame
                && index != next
            {
                self.lose(index.wrapping_sub(1), out);
            }
            self.next_frame = Some(index);
            self.frame = Some(PendingFrame {
                index,
                last_block: h.last_block_index(),
                timestamp: h.timestamp,
                first_packet: self.arrived,
                blocks: Default::default(),
            });
        }
        let Some(frame) = self.frame.as_mut() else {
            return;
        };

        let b = h.block_index();
        if b > frame.last_block || h.last_block_index() != frame.last_block {
            return;
        }
        if frame.blocks[b].is_none() {
            let data = h.data_shards();
            let parity = if h.fec_percentage() == 0 {
                0
            } else {
                h.parity_shards()
            };
            // Parity needs the block to fit the 8-bit code; without parity the 10-bit FEC index is the limit.
            if (parity > 0 && data + parity > crate::fec::MAX_SHARDS)
                || h.fec_index() >= data + parity
            {
                return;
            }
            frame.blocks[b] = Some(Block {
                first_sequence: h.sequence.wrapping_sub(h.fec_index() as u16),
                data_shards: data,
                shards: vec![None; data + parity],
                received: 0,
                payloads: None,
            });
        }
        let Some(block) = frame.blocks[b].as_mut() else {
            return;
        };
        if block.payloads.is_some() {
            return; // A late packet of a block already complete.
        }
        let pos = h.sequence.wrapping_sub(block.first_sequence) as usize;
        if pos >= block.shards.len() || block.shards[pos].is_some() {
            return;
        }
        let mut shard = packet.to_vec();
        shard.resize(self.config.shard_len(), 0);
        block.shards[pos] = Some(shard);
        block.received += 1;

        // A block short of packets is only known lost once a later frame starts.
        if block.received < block.data_shards {
            return;
        }
        match block.complete() {
            Some(payloads) => block.payloads = Some(payloads),
            None => {
                self.frame = None;
                return self.lose(index, out);
            }
        }
        if frame.blocks[..=frame.last_block]
            .iter()
            .all(|b| b.as_ref().is_some_and(|b| b.payloads.is_some()))
            && let Some(f) = self.frame.take()
        {
            self.finish_frame(f, out);
        }
    }

    /// All blocks of `frame` are in: strip the frame header, trim the padding and emit it.
    fn finish_frame(&mut self, pending: PendingFrame, out: &mut Vec<VideoEvent>) {
        let frame = pending.index;
        self.next_frame = Some(frame.wrapping_add(1));
        let payloads: Vec<Vec<u8>> = pending
            .blocks
            .into_iter()
            .flatten()
            .flat_map(|b| b.payloads.unwrap_or_default())
            .collect();

        let Some(first) = payloads.first() else {
            return;
        };
        let header_len = FRAME_HEADER_LEN;
        if first.len() < header_len {
            return self.lose(frame, out);
        }
        let kind = FrameKind::from_byte(first[3]);
        let host_latency = u16::from_le_bytes([first[1], first[2]]);
        let last_len = u16::from_le_bytes([first[4], first[5]]) as usize;
        let full = self.config.payload_len();
        let last_len = if last_len == 0 || last_len > full {
            full
        } else {
            last_len
        };

        let mut data = Vec::with_capacity(payloads.len() * full);
        let count = payloads.len();
        for (i, p) in payloads.into_iter().enumerate() {
            let take = if i + 1 == count { last_len } else { full };
            data.extend_from_slice(&p[..take.min(p.len())]);
        }
        if data.len() < header_len {
            return self.lose(frame, out);
        }
        data.drain(..header_len);

        if self.waiting_for_idr {
            if kind != FrameKind::Idr {
                // Ask (again) when no request is out, or the last one seems lost.
                self.dropped_while_waiting += 1;
                if !self.idr_requested || self.dropped_while_waiting >= IDR_REQUEST_REPEAT {
                    self.request_idr(frame, out);
                }
                return;
            }
            self.waiting_for_idr = false;
            self.idr_requested = false;
        }
        out.push(VideoEvent::Frame(VideoFrame {
            index: frame,
            kind,
            rtp_timestamp: pending.timestamp,
            host_latency,
            data,
            received: pending
                .first_packet
                .zip(self.arrived)
                .map(|(first, complete)| Received { first, complete }),
        }));
    }

    /// `frame` cannot be rebuilt: drop what is held of it, skip to the next one and ask for an IDR frame.
    fn lose(&mut self, frame: u32, out: &mut Vec<VideoEvent>) {
        self.frame = None;
        if self.next_frame.is_none_or(|next| !before32(frame, next)) {
            self.next_frame = Some(frame.wrapping_add(1));
        }
        self.waiting_for_idr = true;
        if !self.idr_requested {
            self.request_idr(frame, out);
        }
    }

    /// A frame is partly received.
    pub fn has_pending(&self) -> bool {
        self.frame.is_some()
    }

    /// No packet came for [`FRAME_TIMEOUT`]: the partly received frame will not complete, so it is lost.
    pub fn expire(&mut self, out: &mut Vec<VideoEvent>) {
        if let Some(f) = self.frame.take() {
            self.lose(f.index, out);
        }
    }

    fn request_idr(&mut self, lost_frame: u32, out: &mut Vec<VideoEvent>) {
        self.idr_requested = true;
        self.asked_at = self.arrived;
        self.dropped_while_waiting = 0;
        out.push(VideoEvent::RequestIdr { lost_frame });
    }
}

/// A partly received frame with no new packet for this long is lost (the Host went quiet mid-frame).
pub const FRAME_TIMEOUT: Duration = Duration::from_millis(100);

/// How often the client pings the Host's video and audio ports, which keeps the Host sending.
pub const PING_INTERVAL: Duration = Duration::from_millis(500);

/// The ping packet to send: the 16-byte ping payload from the Stream's setup and a big-endian counter, or the
/// legacy `PING` when the Host gave no payload.
pub fn ping_packet(payload: Option<&[u8; 16]>, count: u32) -> Vec<u8> {
    match payload {
        Some(p) => {
            let mut v = p.to_vec();
            v.extend_from_slice(&count.to_be_bytes());
            v
        }
        None => b"PING".to_vec(),
    }
}

/// Receives the video stream on `socket` (connected to the Host's video port), pinging the Host every
/// [`PING_INTERVAL`], and sends what the depacketizer emits to `events`. Returns when `events` is closed or
/// the socket fails; a datagram the network refuses is only lost ([`unless_refused`]).
pub async fn receive_video(
    socket: UdpSocket,
    config: VideoConfig,
    ping_payload: Option<[u8; 16]>,
    events: mpsc::Sender<VideoEvent>,
) -> std::io::Result<()> {
    receive_video_with_key(socket, config, None, ping_payload, events).await
}

/// [`receive_video`] for a Stream that may have video encryption on: `key` is the Stream key when it is.
pub async fn receive_video_with_key(
    socket: UdpSocket,
    config: VideoConfig,
    key: Option<AesKey>,
    ping_payload: Option<[u8; 16]>,
    events: mpsc::Sender<VideoEvent>,
) -> std::io::Result<()> {
    let mut depacketizer = match &key {
        Some(key) => VideoDepacketizer::encrypted(config, key),
        None => VideoDepacketizer::new(config),
    };
    let mut buf = vec![0u8; config.shard_len() + ENCRYPTED_HEADER_LEN + 64];
    let mut out = Vec::new();
    let mut ping = tokio::time::interval(PING_INTERVAL);
    let mut count = 0u32;
    let mut last_packet = tokio::time::Instant::now();
    loop {
        tokio::select! {
            _ = ping.tick() => {
                count = count.wrapping_add(1);
                unless_refused(socket.send(&ping_packet(ping_payload.as_ref(), count)).await)?;
            }
            _ = tokio::time::sleep_until(last_packet + FRAME_TIMEOUT), if depacketizer.has_pending() => {
                depacketizer.expire(&mut out);
            }
            n = socket.recv(&mut buf) => {
                if let Some(n) = unless_refused(n)? {
                    last_packet = tokio::time::Instant::now();
                    depacketizer.push_at(&buf[..n], Instant::now(), &mut out);
                }
            }
        }
        for event in out.drain(..) {
            if events.send(event).await.is_err() {
                return Ok(());
            }
        }
    }
}
