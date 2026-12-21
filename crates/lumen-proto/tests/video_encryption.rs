//! Encrypted video: synthetic frames are packetized the way the Host (Sunshine, Apollo) does, then every
//! packet (data and parity) is sealed on its own with AES-128-GCM under the Stream key behind the 32-byte
//! encrypted video header (`SUN stream.cpp` `video_packet_enc_prefix_t`). The depacketizer must give back the
//! same frames as from the unencrypted packets, also when a lost packet is rebuilt by FEC.

use aes_gcm::aead::AeadInPlace;
use aes_gcm::{Aes128Gcm, KeyInit, Nonce};
use lumen_crypto::AesKey;
use lumen_proto::fec::{MAX_SHARDS, ReedSolomon};
use lumen_proto::video::{
    ENCRYPTED_HEADER_LEN, FrameKind, MAX_FEC_BLOCKS, VIDEO_PACKET_PREFIX_LEN, VideoConfig,
    VideoDepacketizer, VideoEvent, VideoFrame, VideoPacketHeader,
};

const KEY: [u8; 16] = *b"lumen-test-key-1";

/// A small deterministic generator, so failures repeat.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn bytes(&mut self, n: usize) -> Vec<u8> {
        (0..n).map(|_| self.next() as u8).collect()
    }

    fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            v.swap(i, self.below(i + 1));
        }
    }
}

/// The Host's video sender: frame header, packet headers before every payload, up to 4 FEC blocks,
/// Reed-Solomon parity over whole packets, then the RTP and FEC fields; and, with a key, the sealing.
struct HostVideo {
    packet_size: usize,
    sequence: u16,
    cipher: Aes128Gcm,
    /// The Host's 64-bit IV counter (`session->video.gcm_iv_counter`).
    iv_counter: u64,
}

impl HostVideo {
    fn new(packet_size: usize) -> Self {
        Self {
            packet_size,
            sequence: 1_000,
            cipher: Aes128Gcm::new(&KEY.into()),
            iv_counter: 0,
        }
    }

    fn config(&self) -> VideoConfig {
        VideoConfig {
            packet_size: self.packet_size,
        }
    }

    /// The packets of one frame, in the clear (what the Host sends with video encryption off).
    fn packetize(&mut self, frame_index: u32, kind: u8, frame: &[u8]) -> Vec<Vec<u8>> {
        let payload_len = self.packet_size - 16;
        let blocksize = self.packet_size + 16;
        let fec_percentage = 20;
        let min_parity = 2;

        let mut stream = vec![0x01, 0x34, 0x12, kind];
        let mut last = (frame.len() + 8) % payload_len;
        if last == 0 {
            last = payload_len;
        }
        stream.extend_from_slice(&(last as u16).to_le_bytes());
        stream.extend_from_slice(&[0, 0]);
        stream.extend_from_slice(frame);

        let mut payload = Vec::new();
        for chunk in stream.chunks(payload_len) {
            payload.extend_from_slice(&[0u8; VIDEO_PACKET_PREFIX_LEN]);
            payload.extend_from_slice(chunk);
        }

        let max_data_shards = MAX_SHARDS * 100 / (100 + fec_percentage);
        let blocks = payload.len().div_ceil(max_data_shards * blocksize);
        assert!(blocks <= MAX_FEC_BLOCKS, "test frames stay within FEC");
        let aligned = (payload.len() / blocks).div_ceil(blocksize) * blocksize;
        let timestamp = frame_index.wrapping_mul(1500);

        let mut packets = Vec::new();
        for b in 0..blocks {
            let end = if b + 1 == blocks {
                payload.len()
            } else {
                (b + 1) * aligned
            };
            let mut block = payload[b * aligned..end].to_vec();
            let data_shards = block.len().div_ceil(blocksize);
            let multi_fec_blocks = ((b << 4) | ((blocks - 1) << 6)) as u8;
            for x in 0..data_shards {
                let p = &mut block[x * blocksize..];
                p[16..20].copy_from_slice(&((self.sequence as u32 + x as u32) << 8).to_le_bytes());
                p[20..24].copy_from_slice(&frame_index.to_le_bytes());
                let mut flags = 0x1;
                if x == 0 {
                    flags |= 0x4;
                }
                if x + 1 == data_shards {
                    flags |= 0x2;
                }
                p[24] = flags;
                p[26] = 0x10;
                p[27] = multi_fec_blocks;
            }
            block.resize(data_shards * blocksize, 0);

            let mut parity = (data_shards * fec_percentage).div_ceil(100);
            let mut percentage = fec_percentage;
            if parity < min_parity {
                parity = min_parity;
                percentage = 100 * parity / data_shards;
            }
            let mut shards: Vec<Vec<u8>> = block.chunks(blocksize).map(<[u8]>::to_vec).collect();
            shards.resize(data_shards + parity, vec![0; blocksize]);
            ReedSolomon::new(data_shards, parity)
                .unwrap()
                .encode(&mut shards)
                .unwrap();

            for (x, p) in shards.iter_mut().enumerate() {
                let fec_info = (x << 12 | data_shards << 22 | percentage << 4) as u32;
                p[28..32].copy_from_slice(&fec_info.to_le_bytes());
                p[0] = 0x90;
                p[2..4].copy_from_slice(&self.sequence.wrapping_add(x as u16).to_be_bytes());
                p[4..8].copy_from_slice(&timestamp.to_be_bytes());
                p[27] = multi_fec_blocks;
                p[20..24].copy_from_slice(&frame_index.to_le_bytes());
            }
            self.sequence = self.sequence.wrapping_add(shards.len() as u16);
            packets.extend(shards);
        }
        packets
    }

    /// Seals one finished packet as the Host does: IV = the counter (little-endian) with `'V'` in byte 11, the
    /// frame number in clear, the tag, then the whole packet encrypted in place, no associated data.
    fn seal(&mut self, frame_index: u32, packet: &[u8]) -> Vec<u8> {
        let mut iv = [0u8; 12];
        iv[..8].copy_from_slice(&self.iv_counter.to_le_bytes());
        iv[11] = b'V';
        self.iv_counter += 1;
        let mut body = packet.to_vec();
        let tag = self
            .cipher
            .encrypt_in_place_detached(Nonce::from_slice(&iv), &[], &mut body)
            .unwrap();
        let mut sealed = Vec::with_capacity(ENCRYPTED_HEADER_LEN + body.len());
        sealed.extend_from_slice(&iv);
        sealed.extend_from_slice(&frame_index.to_le_bytes());
        sealed.extend_from_slice(&tag);
        sealed.extend_from_slice(&body);
        sealed
    }

    /// The same frame twice: in the clear and sealed, packet for packet.
    fn both(&mut self, frame_index: u32, kind: u8, frame: &[u8]) -> (Vec<Vec<u8>>, Vec<Vec<u8>>) {
        let plain = self.packetize(frame_index, kind, frame);
        let sealed = plain.iter().map(|p| self.seal(frame_index, p)).collect();
        (plain, sealed)
    }
}

fn feed(depacketizer: &mut VideoDepacketizer, packets: &[Vec<u8>]) -> Vec<VideoEvent> {
    let mut out = Vec::new();
    for p in packets {
        depacketizer.push(p, &mut out);
    }
    out
}

fn frame(index: u32, kind: FrameKind, data: &[u8]) -> VideoEvent {
    VideoEvent::Frame(VideoFrame {
        index,
        kind,
        rtp_timestamp: index.wrapping_mul(1500),
        host_latency: 0x1234,
        data: data.to_vec(),
        received: None,
    })
}

fn key() -> AesKey {
    AesKey::from_bytes(KEY)
}

/// Positions in `plain` (and `sealed`) of the data packets that are the first of their FEC block.
fn first_data_packets(plain: &[Vec<u8>]) -> Vec<usize> {
    plain
        .iter()
        .enumerate()
        .filter(|(_, p)| VideoPacketHeader::parse(p).unwrap().0.fec_index() == 0)
        .map(|(i, _)| i)
        .collect()
}

#[test]
fn sealed_packets_give_the_same_frames_as_plain_ones() {
    let mut rng = Rng(0x0e1c_2024);
    // 1360: the 1392 local packet size less the 32-byte header, as announced with video encryption on.
    let mut host = HostVideo::new(1360);
    let mut plain_client = VideoDepacketizer::new(host.config());
    let mut sealed_client = VideoDepacketizer::encrypted(host.config(), &key());
    let payload = host.packet_size - 16;
    for (i, size) in [1, payload - 8, payload, 5000, 90_000, 300_000, 17]
        .into_iter()
        .enumerate()
    {
        let index = 10 + i as u32;
        let (kind, byte) = if i == 0 {
            (FrameKind::Idr, 2)
        } else {
            (FrameKind::Predicted, 1)
        };
        let data = rng.bytes(size);
        let (plain, mut sealed) = host.both(index, byte, &data);
        assert!(
            sealed
                .iter()
                .all(|p| p.len() == host.config().shard_len() + ENCRYPTED_HEADER_LEN)
        );
        rng.shuffle(&mut sealed);
        let expected = vec![frame(index, kind, &data)];
        assert_eq!(
            feed(&mut plain_client, &plain),
            expected,
            "plain, {size} bytes"
        );
        assert_eq!(
            feed(&mut sealed_client, &sealed),
            expected,
            "sealed, {size} bytes"
        );
    }
}

#[test]
fn a_lost_sealed_packet_is_rebuilt_by_fec() {
    let mut rng = Rng(42);
    let mut host = HostVideo::new(1024);
    let mut client = VideoDepacketizer::encrypted(host.config(), &key());
    // One FEC block, then three; the first data packet of each block is lost (in block 0 the one with the
    // frame header).
    for (index, size, blocks) in [(0u32, 3_000usize, 1usize), (1, 600_000, 3)] {
        let kind = if index == 0 { 2 } else { 1 };
        let data = rng.bytes(size);
        let (plain, sealed) = host.both(index, kind, &data);
        let lost = first_data_packets(&plain);
        assert_eq!(lost.len(), blocks);
        let kept: Vec<Vec<u8>> = sealed
            .into_iter()
            .enumerate()
            .filter(|(i, _)| !lost.contains(i))
            .map(|(_, p)| p)
            .collect();
        let want = if index == 0 {
            FrameKind::Idr
        } else {
            FrameKind::Predicted
        };
        assert_eq!(feed(&mut client, &kept), vec![frame(index, want, &data)]);
    }
}

#[test]
fn a_damaged_packet_counts_as_lost() {
    let mut rng = Rng(7);
    let mut host = HostVideo::new(1024);
    let mut client = VideoDepacketizer::encrypted(host.config(), &key());
    let data = rng.bytes(6_000);
    let (_, mut sealed) = host.both(0, 2, &data);
    // One flipped bit in the ciphertext and one in the tag: neither opens, and FEC rebuilds both.
    sealed[0][ENCRYPTED_HEADER_LEN + 40] ^= 0x01;
    sealed[1][20] ^= 0x80;
    assert_eq!(
        feed(&mut client, &sealed),
        vec![frame(0, FrameKind::Idr, &data)]
    );
}

#[test]
fn wrong_key_or_clear_packets_give_no_picture_but_ask_for_an_idr_frame() {
    let mut rng = Rng(9);
    let mut host = HostVideo::new(1024);
    let data = rng.bytes(4_000);
    let (plain, sealed) = host.both(0, 2, &data);
    let next = host.both(1, 1, &rng.bytes(100)).1;

    let mut wrong = VideoDepacketizer::encrypted(host.config(), &AesKey::from_bytes([0x55; 16]));
    assert!(feed(&mut wrong, &sealed).is_empty());
    assert!(!wrong.has_pending());

    // Packets in the clear on a Stream set up with video encryption do not open either.
    let mut client = VideoDepacketizer::encrypted(host.config(), &key());
    assert!(feed(&mut client, &plain).is_empty());
    // A sealed frame after a frame lost entirely: no picture (it is not an IDR frame), so ask for one.
    let events = feed(&mut client, &next);
    assert!(
        matches!(events.as_slice(), [VideoEvent::RequestIdr { .. }]),
        "{events:?}"
    );
}

#[test]
fn late_packets_of_a_finished_frame_are_ignored() {
    let mut rng = Rng(11);
    let mut host = HostVideo::new(1024);
    let mut client = VideoDepacketizer::encrypted(host.config(), &key());
    let first = rng.bytes(5_000);
    let (_, sealed0) = host.both(0, 2, &first);
    let (last, early) = sealed0.split_last().unwrap();
    // The frame completes without its last parity packet.
    assert_eq!(
        feed(&mut client, early),
        vec![frame(0, FrameKind::Idr, &first)]
    );
    let second = rng.bytes(300);
    let (_, sealed1) = host.both(1, 1, &second);
    assert_eq!(
        feed(&mut client, &sealed1),
        vec![frame(1, FrameKind::Predicted, &second)]
    );
    // The parity packet of frame 0 turns up late: nothing happens.
    assert!(feed(&mut client, std::slice::from_ref(last)).is_empty());
    assert!(!client.has_pending());
}

/// How much opening packets costs: the same frames through a plain and an encrypted depacketizer, timed.
/// Not part of the gate; run it by hand, in release, on the machine to measure (F24a measured the desktop; the T490 was offline):
/// `cargo test --release -p lumen-proto --test video_encryption -- --ignored --nocapture`.
#[test]
#[ignore]
fn opening_cost() {
    use std::time::Instant;
    const FRAMES: u32 = 600;
    const FRAME_BYTES: usize = 60_000;
    let mut rng = Rng(7);
    let mut host = HostVideo::new(1360);
    let mut frames = Vec::new();
    for index in 0..FRAMES {
        let byte = if index == 0 { 2 } else { 1 };
        frames.push(host.both(index, byte, &rng.bytes(FRAME_BYTES)));
    }
    let packets: usize = frames.iter().map(|(plain, _)| plain.len()).sum();
    let time = |client: &mut VideoDepacketizer, sealed: bool| {
        let start = Instant::now();
        let mut got = 0;
        for (plain, enc) in &frames {
            got += feed(client, if sealed { enc } else { plain }).len();
        }
        assert_eq!(got, FRAMES as usize);
        start.elapsed()
    };
    let plain = time(&mut VideoDepacketizer::new(host.config()), false);
    let sealed = time(&mut VideoDepacketizer::encrypted(host.config(), &key()), true);
    let mb = (FRAMES as usize * FRAME_BYTES) as f64 / 1e6;
    let per_packet = |d: std::time::Duration| d.as_secs_f64() * 1e6 / packets as f64;
    println!(
        "{packets} packets, {mb:.0} MB: plain {:.2} us/packet ({:.0} MB/s), encrypted {:.2} us/packet ({:.0} MB/s), opening adds {:.2} us/packet",
        per_packet(plain),
        mb / plain.as_secs_f64(),
        per_packet(sealed),
        mb / sealed.as_secs_f64(),
        per_packet(sealed) - per_packet(plain),
    );
}
