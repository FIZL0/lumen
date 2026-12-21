//! Video and audio streams with FEC: synthetic frames are packetized the way the Host (Sunshine, Apollo)
//! does, packets are dropped and reordered, and the depacketizers must give back the exact frames, or ask for
//! an IDR frame when the loss is beyond what FEC can rebuild.

use aes::Aes128;
use aes::cipher::{BlockEncrypt, KeyInit, generic_array::GenericArray};
use lumen_crypto::AesKey;
use std::time::{Duration, Instant};

use lumen_proto::audio::{AudioDepacketizer, AudioEvent, AudioFrame, AudioKey, audio_iv};
use lumen_proto::fec::{MAX_SHARDS, ReedSolomon};
use lumen_proto::video::{
    FrameKind, MAX_FEC_BLOCKS, Received, VIDEO_PACKET_PREFIX_LEN, VideoConfig, VideoDepacketizer,
    VideoEvent, VideoFrame, VideoPacketHeader,
};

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

/// The Host's video sender, step for step: frame header, packet headers inserted every payload, the frame cut
/// into up to 4 FEC blocks, Reed-Solomon parity over whole packets, then the RTP and FEC fields.
struct HostVideo {
    packet_size: usize,
    fec_percentage: usize,
    min_parity: usize,
    sequence: u16,
}

impl HostVideo {
    fn new(packet_size: usize) -> Self {
        Self {
            packet_size,
            fec_percentage: 20,
            min_parity: 2,
            sequence: 40_000,
        }
    }

    fn config(&self) -> VideoConfig {
        VideoConfig {
            packet_size: self.packet_size,
        }
    }

    fn packetize(&mut self, frame_index: u32, kind: u8, frame: &[u8]) -> Vec<Vec<u8>> {
        let payload_len = self.packet_size - 16;
        let blocksize = self.packet_size + 16;

        let mut stream = vec![0x01, 0x34, 0x12, kind];
        let mut last = (frame.len() + 8) % payload_len;
        if last == 0 {
            last = payload_len;
        }
        stream.extend_from_slice(&(last as u16).to_le_bytes());
        stream.extend_from_slice(&[0, 0]);
        stream.extend_from_slice(frame);

        // Room for the packet headers before every payload-sized slice.
        let mut payload = Vec::new();
        for chunk in stream.chunks(payload_len) {
            payload.extend_from_slice(&[0u8; VIDEO_PACKET_PREFIX_LEN]);
            payload.extend_from_slice(chunk);
        }

        let mut fec_percentage = self.fec_percentage;
        let max_data_shards = MAX_SHARDS * 100 / (100 + fec_percentage);
        let max_per_block = max_data_shards * blocksize;
        let mut blocks = payload.len().div_ceil(max_per_block);
        if blocks > MAX_FEC_BLOCKS {
            fec_percentage = 0;
            blocks = MAX_FEC_BLOCKS;
        }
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
            if parity < self.min_parity && fec_percentage != 0 {
                parity = self.min_parity;
                percentage = 100 * parity / data_shards;
            }
            let mut shards: Vec<Vec<u8>> = block.chunks(blocksize).map(<[u8]>::to_vec).collect();
            shards.resize(data_shards + parity, vec![0; blocksize]);
            if percentage != 0 {
                ReedSolomon::new(data_shards, parity)
                    .unwrap()
                    .encode(&mut shards)
                    .unwrap();
            }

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
}

/// Drops `per_block(parity)` packets of each FEC block at random and shuffles the rest.
fn lossy(rng: &mut Rng, packets: Vec<Vec<u8>>, per_block: impl Fn(usize) -> usize) -> Vec<Vec<u8>> {
    let mut by_block: Vec<Vec<Vec<u8>>> = Vec::new();
    for p in packets {
        let (h, _) = VideoPacketHeader::parse(&p).unwrap();
        if by_block.len() <= h.block_index() {
            by_block.push(Vec::new());
        }
        by_block[h.block_index()].push(p);
    }
    let mut kept = Vec::new();
    for mut block in by_block {
        let (h, _) = VideoPacketHeader::parse(&block[0]).unwrap();
        let parity = if h.fec_percentage() == 0 {
            0
        } else {
            h.parity_shards()
        };
        for _ in 0..per_block(parity).min(block.len()) {
            let i = rng.below(block.len());
            block.remove(i);
        }
        kept.extend(block);
    }
    rng.shuffle(&mut kept);
    kept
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

#[test]
fn video_drops_within_the_fec_limit_give_back_the_exact_frame() {
    let mut rng = Rng(0x5eed_1234_abcd_0001);
    let mut host = HostVideo::new(256);
    let mut client = VideoDepacketizer::new(host.config());
    let payload = host.packet_size - 16;
    // Sizes around packet boundaries, plus frames big enough for 2, 3 and 4 FEC blocks.
    let sizes = [
        1,
        payload - 8,
        payload - 7,
        payload,
        5000,
        70_000,
        130_000,
        200_000,
        20,
        3 * payload - 8,
    ];
    for (i, &size) in sizes.iter().enumerate() {
        let index = i as u32;
        let (kind, byte) = if i == 0 {
            (FrameKind::Idr, 2)
        } else {
            (FrameKind::Predicted, 1)
        };
        let data = rng.bytes(size);
        let packets = lossy(&mut rng, host.packetize(index, byte, &data), |parity| {
            parity
        });
        let events = feed(&mut client, &packets);
        assert_eq!(
            events,
            vec![frame(index, kind, &data)],
            "frame {index} of {size} bytes"
        );
    }
}

#[test]
fn a_frame_says_when_its_first_and_last_packets_arrived() {
    let mut rng = Rng(0x5eed_1234_abcd_0010);
    let mut host = HostVideo::new(256);
    let mut client = VideoDepacketizer::new(host.config());
    let packets = host.packetize(0, 2, &rng.bytes(2000));
    let start = Instant::now();
    let mut out = Vec::new();
    let mut last = start;
    for (i, packet) in packets.iter().enumerate() {
        if out.is_empty() {
            last = start + Duration::from_millis(i as u64);
        }
        client.push_at(packet, start + Duration::from_millis(i as u64), &mut out);
    }
    let [VideoEvent::Frame(f)] = &out[..] else {
        panic!("one frame expected: {out:?}");
    };
    assert!(last > start);
    let want = Received { first: start, complete: last };
    assert_eq!(f.received, Some(want));
}

#[test]
fn video_frame_too_big_for_fec_still_arrives_whole_without_loss() {
    let mut rng = Rng(77);
    let mut host = HostVideo::new(128);
    let mut client = VideoDepacketizer::new(host.config());
    // More than 4 blocks' worth: the Host turns FEC off for the frame.
    let data = rng.bytes(140_000);
    let packets = lossy(&mut rng, host.packetize(0, 2, &data), |_| 0);
    let (h, _) = VideoPacketHeader::parse(&packets[0]).unwrap();
    assert_eq!(h.fec_percentage(), 0);
    assert_eq!(
        feed(&mut client, &packets),
        vec![frame(0, FrameKind::Idr, &data)]
    );
}

#[test]
fn video_loss_beyond_the_fec_limit_requests_an_idr_frame() {
    let mut rng = Rng(0xfeed);
    let mut host = HostVideo::new(512);
    let mut client = VideoDepacketizer::new(host.config());

    let idr = rng.bytes(9000);
    assert_eq!(
        feed(&mut client, &host.packetize(0, 2, &idr)),
        vec![frame(0, FrameKind::Idr, &idr)]
    );

    // One packet more than the parity can cover.
    let lost = rng.bytes(9000);
    let packets = lossy(&mut rng, host.packetize(1, 1, &lost), |parity| parity + 1);
    let mut events = feed(&mut client, &packets);

    // The next frame shows the loss; it refers to the lost one, so it is dropped too.
    let next = rng.bytes(3000);
    events.extend(feed(&mut client, &host.packetize(2, 1, &next)));
    assert_eq!(events, vec![VideoEvent::RequestIdr { lost_frame: 1 }]);

    // Nothing more is asked for while waiting, and the new IDR frame resumes the stream.
    assert_eq!(feed(&mut client, &host.packetize(3, 1, &next)), vec![]);
    let idr = rng.bytes(12_000);
    assert_eq!(
        feed(&mut client, &host.packetize(4, 2, &idr)),
        vec![frame(4, FrameKind::Idr, &idr)]
    );
    let p = rng.bytes(700);
    assert_eq!(
        feed(&mut client, &host.packetize(5, 1, &p)),
        vec![frame(5, FrameKind::Predicted, &p)]
    );
}

#[test]
fn video_lost_block_of_a_multi_block_frame_requests_an_idr_frame() {
    let mut rng = Rng(99);
    let mut host = HostVideo::new(256);
    let mut client = VideoDepacketizer::new(host.config());
    let idr = rng.bytes(500);
    assert_eq!(
        feed(&mut client, &host.packetize(0, 2, &idr)),
        vec![frame(0, FrameKind::Idr, &idr)]
    );

    let big = rng.bytes(130_000);
    let packets = host.packetize(1, 1, &big);
    // Lose block 1 of 3 entirely.
    let kept: Vec<Vec<u8>> = packets
        .into_iter()
        .filter(|p| VideoPacketHeader::parse(p).unwrap().0.block_index() != 1)
        .collect();
    // Blocks may come in any order within a frame, so the loss shows when the next frame starts.
    let mut events = feed(&mut client, &kept);
    events.extend(feed(&mut client, &host.packetize(2, 1, &rng.bytes(800))));
    assert_eq!(events, vec![VideoEvent::RequestIdr { lost_frame: 1 }]);
}

#[test]
fn video_whole_frame_missing_requests_an_idr_frame() {
    let mut rng = Rng(5);
    let mut host = HostVideo::new(1024);
    let mut client = VideoDepacketizer::new(host.config());
    let idr = rng.bytes(4000);
    assert_eq!(
        feed(&mut client, &host.packetize(0, 2, &idr)),
        vec![frame(0, FrameKind::Idr, &idr)]
    );
    let _never_arrives = host.packetize(1, 1, &rng.bytes(4000));
    assert_eq!(
        feed(&mut client, &host.packetize(2, 1, &rng.bytes(4000))),
        vec![VideoEvent::RequestIdr { lost_frame: 1 }]
    );
}

/// The Host's audio sender: AES-128-CBC per packet, and 2 parity packets after each block of 4.
struct HostAudio {
    key: [u8; 16],
    key_id: i32,
    sequence: u16,
    block: Vec<Vec<u8>>,
    base: u16,
}

impl HostAudio {
    fn encrypt(&self, sequence: u16, plain: &[u8]) -> Vec<u8> {
        let cipher = Aes128::new(GenericArray::from_slice(&self.key));
        let pad = 16 - plain.len() % 16;
        let mut data = plain.to_vec();
        data.extend(std::iter::repeat_n(pad as u8, pad));
        let mut prev = audio_iv(self.key_id, sequence);
        for chunk in data.as_chunks_mut::<16>().0 {
            chunk.iter_mut().zip(prev).for_each(|(b, p)| *b ^= p);
            let block = GenericArray::from_mut_slice(chunk);
            cipher.encrypt_block(block);
            prev.copy_from_slice(chunk);
        }
        data
    }

    fn send(&mut self, opus: &[u8]) -> Vec<Vec<u8>> {
        let seq = self.sequence;
        let payload = self.encrypt(seq, opus);
        let mut packet = vec![0x80, 97];
        packet.extend_from_slice(&seq.to_be_bytes());
        packet.extend_from_slice(&(seq as u32 * 240).to_be_bytes());
        packet.extend_from_slice(&[0; 4]);
        packet.extend_from_slice(&payload);
        let mut out = vec![packet];

        if seq.is_multiple_of(4) {
            self.block.clear();
            self.base = seq;
        }
        self.block.push(payload);
        if seq % 4 == 3 {
            let len = self.block[0].len();
            let mut shards = self.block.clone();
            shards.resize(6, vec![0; len]);
            ReedSolomon::audio().encode(&mut shards).unwrap();
            for x in 0..2u16 {
                let mut p = vec![0x80, 127];
                p.extend_from_slice(&seq.wrapping_add(x + 1).to_be_bytes());
                p.extend_from_slice(&[0; 8]);
                p.extend_from_slice(&[x as u8, 97]);
                p.extend_from_slice(&self.base.to_be_bytes());
                p.extend_from_slice(&(self.base as u32 * 240).to_be_bytes());
                p.extend_from_slice(&[0; 4]);
                p.extend_from_slice(&shards[4 + x as usize]);
                out.push(p);
            }
        }
        self.sequence = self.sequence.wrapping_add(1);
        out
    }
}

/// Builds `blocks` audio blocks (4 Opus frames each, one size per stream as the Host's CBR Opus gives).
fn audio_stream(
    rng: &mut Rng,
    host: &mut HostAudio,
    blocks: usize,
) -> (Vec<AudioFrame>, Vec<Vec<Vec<u8>>>) {
    let mut frames = Vec::new();
    let mut packets = Vec::new();
    for _ in 0..blocks {
        let mut block = Vec::new();
        for _ in 0..4 {
            let opus = rng.bytes(117);
            frames.push(AudioFrame {
                sequence: host.sequence,
                data: opus.clone(),
            });
            block.extend(host.send(&opus));
        }
        packets.push(block);
    }
    (frames, packets)
}

fn audio_host(rng: &mut Rng) -> (HostAudio, AudioKey) {
    let key: [u8; 16] = rng.bytes(16).try_into().unwrap();
    // Start near the wrap so the 16-bit sequence rolls over mid-test.
    let host = HostAudio {
        key,
        key_id: -12345,
        sequence: 65_520,
        block: Vec::new(),
        base: 0,
    };
    (
        host,
        AudioKey {
            key: AesKey::from_bytes(key),
            key_id: -12345,
        },
    )
}

#[test]
fn audio_drops_within_the_fec_limit_give_back_every_frame_in_order() {
    let mut rng = Rng(0xa0d10);
    let (mut host, key) = audio_host(&mut rng);
    let (frames, blocks) = audio_stream(&mut rng, &mut host, 12);
    let mut client = AudioDepacketizer::new(Some(key));
    let mut out = Vec::new();
    for mut block in blocks {
        for _ in 0..2 {
            let i = rng.below(block.len());
            block.remove(i);
        }
        rng.shuffle(&mut block);
        for p in block {
            client.push(&p, &mut out);
        }
    }
    let expected: Vec<AudioEvent> = frames.into_iter().map(AudioEvent::Frame).collect();
    assert_eq!(out, expected);
}

#[test]
fn audio_loss_beyond_the_fec_limit_is_marked_lost_in_order() {
    let mut rng = Rng(31337);
    let (mut host, key) = audio_host(&mut rng);
    let (frames, mut blocks) = audio_stream(&mut rng, &mut host, 8);
    // Block 2 loses three data packets and keeps its parity: one frame survives.
    blocks[2].drain(1..4);
    let mut client = AudioDepacketizer::new(Some(key));
    let mut out = Vec::new();
    for p in blocks.into_iter().flatten() {
        client.push(&p, &mut out);
    }
    let lost: Vec<u16> = frames[9..12].iter().map(|f| f.sequence).collect();
    let expected: Vec<AudioEvent> = frames
        .into_iter()
        .map(|f| {
            if lost.contains(&f.sequence) {
                AudioEvent::Lost {
                    sequence: f.sequence,
                }
            } else {
                AudioEvent::Frame(f)
            }
        })
        .collect();
    // The gaps are settled once packets from 2 blocks later arrive; the frames after them follow.
    assert_eq!(out, expected);
}

#[test]
fn video_frame_cut_off_when_the_host_goes_quiet_expires_as_lost() {
    let mut rng = Rng(8);
    let mut host = HostVideo::new(512);
    let mut client = VideoDepacketizer::new(host.config());
    let idr = rng.bytes(3000);
    assert_eq!(
        feed(&mut client, &host.packetize(0, 2, &idr)),
        vec![frame(0, FrameKind::Idr, &idr)]
    );
    let mut packets = host.packetize(1, 1, &rng.bytes(3000));
    packets.truncate(2);
    assert_eq!(feed(&mut client, &packets), vec![]);
    assert!(client.has_pending());
    let mut out = Vec::new();
    client.expire(&mut out);
    assert_eq!(out, vec![VideoEvent::RequestIdr { lost_frame: 1 }]);
    assert!(!client.has_pending());
}

#[test]
fn audio_joined_mid_block_reports_nothing_lost_before_the_first_packet() {
    let mut rng = Rng(4242);
    let (mut host, key) = audio_host(&mut rng);
    let (frames, blocks) = audio_stream(&mut rng, &mut host, 6);
    let mut client = AudioDepacketizer::new(Some(key));
    let mut out = Vec::new();
    // The Client starts listening after the Host sent 3 packets of the first block: its parity cannot
    // rebuild them, and they are not reported lost either.
    for p in blocks.into_iter().flatten().skip(3) {
        client.push(&p, &mut out);
    }
    let expected: Vec<AudioEvent> = frames.into_iter().skip(3).map(AudioEvent::Frame).collect();
    assert_eq!(out, expected);
}
