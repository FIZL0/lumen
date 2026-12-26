//! The Stream's audio: Opus packets over RTP, with the Host's FEC and AES-CBC encryption.
//!
//! The Host sends one Opus frame per RTP packet (payload type 97). After every 4 audio packets, counted from
//! a sequence number that is a multiple of 4, it sends 2 parity packets (payload type 127) with a 12-byte FEC
//! header ([`crate::fec::ReedSolomon::audio`]). With encryption on, each payload is AES-128-CBC with PKCS#7
//! padding under the Stream's key; the IV is `key_id + sequence number` as a big-endian u32, then zeros.
//!
//! [`AudioDepacketizer`] takes packets in any order and emits Opus frames in sequence order, rebuilding lost
//! ones from parity where it can and marking the rest with [`AudioEvent::Lost`] so the decoder can conceal
//! them. Decoding happens elsewhere. [`receive_audio`] runs it over a UDP socket.

use std::collections::VecDeque;

use aes::Aes128;
use aes::cipher::{BlockDecrypt, KeyInit, generic_array::GenericArray};
use lumen_crypto::AesKey;
use tokio::net::UdpSocket;
use tokio::sync::mpsc;

use crate::fec::{AUDIO_DATA_SHARDS, AUDIO_PARITY_SHARDS, ReedSolomon};
use crate::media_socket::unless_refused;
use crate::video::{PING_INTERVAL, RTP_HEADER_LEN, ping_packet};

/// How long after the Stream starts the first audio ping leaves: half a [`PING_INTERVAL`], so it lands
/// midway between two video pings. Apollo 0.4.6 receives video and audio pings into one shared peer address,
/// and when both first pings arrive together it records one socket's port for both streams, so the Stream
/// gets only video or only audio. Sunshine keeps a peer per socket; moonlight-common-c pings from separate
/// threads, which keeps them apart by chance. The delay counts from when the audio receiver starts, so start it
/// together with the video receiver (within a few milliseconds), as lumen-app and the live examples do.
pub const AUDIO_PING_DELAY: std::time::Duration = PING_INTERVAL.checked_div(2).unwrap();

/// RTP payload type of an audio packet.
pub const PAYLOAD_TYPE_AUDIO: u8 = 97;
/// RTP payload type of an audio parity packet.
pub const PAYLOAD_TYPE_FEC: u8 = 127;
/// Bytes of the FEC header after the RTP header of a parity packet.
pub const AUDIO_FEC_HEADER_LEN: usize = 12;
/// Blocks held while waiting for missing packets; once packets of a block this far ahead arrive, the
/// oldest block's gaps are given up as lost.
const MAX_PENDING_BLOCKS: usize = 2;
/// A jump of more blocks than this restarts the queue instead of reporting every packet in between lost.
const RESYNC_BLOCKS: usize = 64;

/// The Stream's audio key, from the launch request.
#[derive(Clone)]
pub struct AudioKey {
    pub key: AesKey,
    /// `rikeyid`.
    pub key_id: i32,
}

/// One Opus frame, decrypted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioFrame {
    pub sequence: u16,
    pub data: Vec<u8>,
}

/// What the audio depacketizer emits, in sequence order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AudioEvent {
    Frame(AudioFrame),
    /// The packet with this sequence number is lost for good: conceal it.
    Lost {
        sequence: u16,
    },
}

struct Block {
    base: u16,
    data: [Option<Vec<u8>>; AUDIO_DATA_SHARDS],
    parity: [Option<Vec<u8>>; AUDIO_PARITY_SHARDS],
}

impl Block {
    fn new(base: u16) -> Self {
        Self {
            base,
            data: Default::default(),
            parity: Default::default(),
        }
    }

    /// Rebuilds missing data from parity when enough shards of one length are in.
    fn recover(&mut self, rs: &ReedSolomon) {
        let have = self.data.iter().chain(&self.parity).flatten().count();
        if have < AUDIO_DATA_SHARDS || self.data.iter().all(Option::is_some) {
            return;
        }
        let mut shards: Vec<Option<Vec<u8>>> =
            self.data.iter().chain(&self.parity).cloned().collect();
        if rs.reconstruct(&mut shards).is_ok() {
            for (slot, shard) in self.data.iter_mut().zip(shards) {
                if slot.is_none() {
                    *slot = shard;
                }
            }
        }
    }
}

/// Puts audio packets back in order; see the module docs.
pub struct AudioDepacketizer {
    key: Option<AudioKey>,
    rs: ReedSolomon,
    /// The next sequence number to emit; `None` before the first audio packet.
    next: Option<u16>,
    /// Blocks from the one holding `next`, in order.
    blocks: VecDeque<Block>,
    /// The first audio packet received (or received after a restart).
    first: Option<u16>,
}

fn block_base(sequence: u16) -> u16 {
    sequence - sequence % AUDIO_DATA_SHARDS as u16
}

impl AudioDepacketizer {
    /// `key` is `None` when the Host sends audio unencrypted.
    pub fn new(key: Option<AudioKey>) -> Self {
        Self {
            key,
            rs: ReedSolomon::audio(),
            next: None,
            blocks: VecDeque::new(),
            first: None,
        }
    }

    /// Takes one UDP packet; frames it completes and losses it settles go to `out`.
    pub fn push(&mut self, packet: &[u8], out: &mut Vec<AudioEvent>) {
        if packet.len() < RTP_HEADER_LEN {
            return;
        }
        let payload_type = packet[1] & 0x7F;
        let sequence = u16::from_be_bytes([packet[2], packet[3]]);
        let (base, slot, payload) = match payload_type {
            PAYLOAD_TYPE_AUDIO => {
                // Start at the first packet's block, whose earlier packets may still come out of order.
                if self.next.is_none() {
                    self.first = Some(sequence);
                }
                let next = *self.next.get_or_insert(block_base(sequence));
                if (sequence.wrapping_sub(next) as i16) < 0 {
                    return; // Already emitted or given up.
                }
                (
                    block_base(sequence),
                    (sequence % AUDIO_DATA_SHARDS as u16) as usize,
                    &packet[RTP_HEADER_LEN..],
                )
            }
            PAYLOAD_TYPE_FEC => {
                let Some(fec) = packet.get(RTP_HEADER_LEN..RTP_HEADER_LEN + AUDIO_FEC_HEADER_LEN)
                else {
                    return;
                };
                let index = fec[0] as usize;
                let base = u16::from_be_bytes([fec[2], fec[3]]);
                if index >= AUDIO_PARITY_SHARDS
                    || base % AUDIO_DATA_SHARDS as u16 != 0
                    || self.next.is_none()
                {
                    return;
                }
                (
                    base,
                    AUDIO_DATA_SHARDS + index,
                    &packet[RTP_HEADER_LEN + AUDIO_FEC_HEADER_LEN..],
                )
            }
            _ => return,
        };
        // Find (or open) the block, giving up on old blocks once this one is too far ahead.
        let (index, front) = loop {
            let Some(next) = self.next else { return };
            if self.blocks.is_empty() {
                self.blocks.push_back(Block::new(block_base(next)));
            }
            let front = self.blocks[0].base;
            let offset = base.wrapping_sub(front) as i16;
            if offset < 0 {
                return;
            }
            let index = offset as usize / AUDIO_DATA_SHARDS;
            if index > RESYNC_BLOCKS {
                // A jump this far is a restarted stream, not loss: start again from here.
                self.blocks.clear();
                self.next = (payload_type == PAYLOAD_TYPE_AUDIO).then_some(sequence);
                self.first = self.next;
                continue;
            }
            if index < MAX_PENDING_BLOCKS {
                break (index, front);
            }
            self.give_up_front(out);
        };
        while self.blocks.len() <= index {
            let b = front.wrapping_add((self.blocks.len() * AUDIO_DATA_SHARDS) as u16);
            self.blocks.push_back(Block::new(b));
        }
        let block = &mut self.blocks[index];
        let shard = if slot < AUDIO_DATA_SHARDS {
            &mut block.data[slot]
        } else {
            &mut block.parity[slot - AUDIO_DATA_SHARDS]
        };
        if shard.is_none() {
            *shard = Some(payload.to_vec());
        }
        block.recover(&self.rs);
        self.emit_ready(out);
    }

    /// Emits frames in order from `next` while they are present.
    fn emit_ready(&mut self, out: &mut Vec<AudioEvent>) {
        while let (Some(next), Some(block)) = (self.next, self.blocks.front_mut()) {
            let slot = next.wrapping_sub(block.base) as usize;
            if slot >= AUDIO_DATA_SHARDS {
                self.blocks.pop_front();
                continue;
            }
            // Cloned, not taken: the shard may still be needed to rebuild a later one in its block.
            let Some(data) = block.data[slot].clone() else {
                return;
            };
            self.emit(next, data, out);
            self.next = Some(next.wrapping_add(1));
        }
    }

    /// Settles the oldest block: what is there is emitted, the gaps are lost.
    fn give_up_front(&mut self, out: &mut Vec<AudioEvent>) {
        let Some(mut block) = self.blocks.pop_front() else {
            return;
        };
        let Some(mut next) = self.next else { return };
        while next.wrapping_sub(block.base) < AUDIO_DATA_SHARDS as u16 {
            match block.data[next.wrapping_sub(block.base) as usize].take() {
                Some(data) => self.emit(next, data, out),
                // Packets before the first one received were never part of this Stream for us.
                None if self
                    .first
                    .is_some_and(|f| (next.wrapping_sub(f) as i16) < 0) => {}
                None => out.push(AudioEvent::Lost { sequence: next }),
            }
            next = next.wrapping_add(1);
        }
        self.next = Some(next);
        self.emit_ready(out);
    }

    fn emit(&self, sequence: u16, data: Vec<u8>, out: &mut Vec<AudioEvent>) {
        let data = match &self.key {
            None => Some(data),
            Some(key) => decrypt(key, sequence, &data),
        };
        match data {
            Some(data) => out.push(AudioEvent::Frame(AudioFrame { sequence, data })),
            None => out.push(AudioEvent::Lost { sequence }),
        }
    }
}

/// The IV for the audio packet with this sequence number.
pub fn audio_iv(key_id: i32, sequence: u16) -> [u8; 16] {
    let mut iv = [0u8; 16];
    iv[..4].copy_from_slice(&(key_id as u32).wrapping_add(sequence as u32).to_be_bytes());
    iv
}

/// AES-128-CBC decryption with PKCS#7 padding; `None` when the data or padding is malformed.
fn decrypt(key: &AudioKey, sequence: u16, data: &[u8]) -> Option<Vec<u8>> {
    if data.is_empty() || !data.len().is_multiple_of(16) {
        return None;
    }
    let cipher = Aes128::new(GenericArray::from_slice(key.key.as_bytes()));
    let mut prev = audio_iv(key.key_id, sequence);
    let mut out = Vec::with_capacity(data.len());
    for chunk in data.as_chunks::<16>().0 {
        let mut block = GenericArray::clone_from_slice(chunk);
        cipher.decrypt_block(&mut block);
        out.extend(block.iter().zip(prev).map(|(b, p)| b ^ p));
        prev.copy_from_slice(chunk);
    }
    let pad = *out.last()? as usize;
    if pad == 0 || pad > 16 || out[out.len() - pad..].iter().any(|&b| b as usize != pad) {
        return None;
    }
    out.truncate(out.len() - pad);
    Some(out)
}

/// Receives the audio stream on `socket` (connected to the Host's audio port), pinging the Host every
/// [`PING_INTERVAL`] from [`AUDIO_PING_DELAY`] on, and sends the depacketizer's events to `events`. Returns
/// when `events` is closed or the socket fails; a datagram the network refuses is only lost ([`unless_refused`]).
pub async fn receive_audio(
    socket: UdpSocket,
    key: Option<AudioKey>,
    ping_payload: Option<[u8; 16]>,
    events: mpsc::Sender<AudioEvent>,
) -> std::io::Result<()> {
    let mut depacketizer = AudioDepacketizer::new(key);
    let mut buf = vec![0u8; 2048];
    let mut out = Vec::new();
    let mut ping = tokio::time::interval_at(tokio::time::Instant::now() + AUDIO_PING_DELAY, PING_INTERVAL);
    let mut count = 0u32;
    loop {
        tokio::select! {
            _ = ping.tick() => {
                count = count.wrapping_add(1);
                unless_refused(socket.send(&ping_packet(ping_payload.as_ref(), count)).await)?;
            }
            n = socket.recv(&mut buf) => {
                let Some(n) = unless_refused(n)? else { continue };
                depacketizer.push(&buf[..n], &mut out);
                for event in out.drain(..) {
                    if events.send(event).await.is_err() {
                        return Ok(());
                    }
                }
            }
        }
    }
}
