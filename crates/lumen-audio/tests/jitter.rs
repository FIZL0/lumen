//! The jitter buffer and the decode path, fed with out-of-order, late, duplicate and missing
//! packets. No audio device is needed: packets are made with opus1's encoder.

use lumen_audio::{AudioStream, JitterBuffer, JitterConfig, OpusConfig, Playout, PushOutcome};
use opus1::multistream::MultistreamEncoder;
use opus1::{Application, SampleRate};

fn pkt(seq: u16) -> Vec<u8> {
    seq.to_le_bytes().to_vec()
}

fn seq_of(p: &Playout) -> Option<u16> {
    match p {
        Playout::Packet(v) => Some(u16::from_le_bytes([v[0], v[1]])),
        _ => None,
    }
}

fn buffer(target: u32, max: u32) -> JitterBuffer {
    JitterBuffer::new(JitterConfig {
        target_depth: target,
        max_depth: max,
    })
}

#[test]
fn default_buffer_is_under_40_ms() {
    let c = JitterConfig::default();
    assert!(
        c.target_depth * 5 < 40,
        "target {} packets of 5 ms",
        c.target_depth
    );
    assert!(c.max_depth * 5 <= 40, "max {} packets of 5 ms", c.max_depth);
}

#[test]
fn waits_for_target_depth_then_plays_in_order() {
    let mut j = buffer(3, 8);
    j.push(10, pkt(10));
    j.push(11, pkt(11));
    assert_eq!(j.pop(), Playout::Buffering);
    j.push(12, pkt(12));
    assert_eq!(seq_of(&j.pop()), Some(10));
    assert_eq!(seq_of(&j.pop()), Some(11));
    assert_eq!(seq_of(&j.pop()), Some(12));
}

#[test]
fn out_of_order_packets_come_out_in_order() {
    let mut j = buffer(4, 8);
    for s in [3u16, 1, 0, 2, 5, 4] {
        assert_eq!(j.push(s, pkt(s)), PushOutcome::Accepted);
    }
    let order: Vec<_> = (0..6).map(|_| seq_of(&j.pop()).unwrap()).collect();
    assert_eq!(order, [0, 1, 2, 3, 4, 5]);
}

#[test]
fn gap_is_concealed_and_late_packet_dropped() {
    let mut j = buffer(3, 8);
    for s in [0u16, 2, 3] {
        j.push(s, pkt(s));
    }
    assert_eq!(seq_of(&j.pop()), Some(0));
    assert_eq!(j.pop(), Playout::Missing, "packet 1 never came: conceal");
    // Packet 1 arrives after its turn.
    assert_eq!(j.push(1, pkt(1)), PushOutcome::Late);
    assert_eq!(seq_of(&j.pop()), Some(2));
    assert_eq!(seq_of(&j.pop()), Some(3));
    let st = j.stats();
    assert_eq!((st.concealed, st.late), (1, 1));
}

#[test]
fn reordered_packet_in_time_fills_the_gap() {
    let mut j = buffer(3, 8);
    for s in [0u16, 2, 3] {
        j.push(s, pkt(s));
    }
    assert_eq!(seq_of(&j.pop()), Some(0));
    assert_eq!(j.push(1, pkt(1)), PushOutcome::Accepted);
    assert_eq!(seq_of(&j.pop()), Some(1));
    assert_eq!(j.stats().concealed, 0);
}

#[test]
fn duplicates_are_ignored() {
    let mut j = buffer(2, 8);
    j.push(7, pkt(7));
    assert_eq!(j.push(7, pkt(7)), PushOutcome::Duplicate);
    j.push(8, pkt(8));
    assert_eq!(seq_of(&j.pop()), Some(7));
    assert_eq!(seq_of(&j.pop()), Some(8));
    assert_eq!(j.stats().duplicates, 1);
}

#[test]
fn overflow_skips_oldest_to_keep_latency_down() {
    let mut j = buffer(2, 4);
    for s in 0u16..4 {
        assert_eq!(j.push(s, pkt(s)), PushOutcome::Accepted);
    }
    assert_eq!(seq_of(&j.pop()), Some(0));
    // A burst: depth would reach 5 (1..=5), over the max of 4: skip back to the target of 2.
    j.push(4, pkt(4));
    assert_eq!(j.push(5, pkt(5)), PushOutcome::Overflow { skipped: 3 });
    assert_eq!(j.depth(), 2);
    assert_eq!(seq_of(&j.pop()), Some(4));
    assert_eq!(seq_of(&j.pop()), Some(5));
    // Skipped packets that arrive again are late.
    assert_eq!(j.push(2, pkt(2)), PushOutcome::Late);
    assert_eq!(j.stats().skipped, 3);
}

#[test]
fn underrun_rebuffers_and_resumes_in_sequence() {
    let mut j = buffer(2, 8);
    j.push(0, pkt(0));
    j.push(1, pkt(1));
    assert_eq!(seq_of(&j.pop()), Some(0));
    assert_eq!(seq_of(&j.pop()), Some(1));
    assert_eq!(j.pop(), Playout::Underrun);
    assert!(!j.is_playing());
    j.push(2, pkt(2));
    assert_eq!(j.pop(), Playout::Buffering);
    j.push(3, pkt(3));
    assert_eq!(seq_of(&j.pop()), Some(2));
    assert_eq!(j.stats().underruns, 1);
}

#[test]
fn sequence_numbers_wrap() {
    let mut j = buffer(4, 8);
    for s in [65534u16, 0, 65535, 1] {
        assert_eq!(j.push(s, pkt(s)), PushOutcome::Accepted);
    }
    let order: Vec<_> = (0..4).map(|_| seq_of(&j.pop()).unwrap()).collect();
    assert_eq!(order, [65534, 65535, 0, 1]);
    assert_eq!(j.push(65535, pkt(65535)), PushOutcome::Late);
}

#[test]
fn far_jump_restarts_the_buffer() {
    let mut j = buffer(1, 8);
    j.push(100, pkt(100));
    assert_eq!(seq_of(&j.pop()), Some(100));
    assert_eq!(j.push(30000, pkt(30000)), PushOutcome::Resync);
    assert_eq!(seq_of(&j.pop()), Some(30000));
    assert_eq!(j.stats().resyncs, 1);
}

#[test]
fn stray_old_packet_is_late_but_a_run_restarts() {
    let mut j = buffer(1, 8);
    j.push(30000, pkt(30000));
    assert_eq!(seq_of(&j.pop()), Some(30000));
    // One stray packet from long ago is dropped, playback goes on.
    assert_eq!(j.push(100, pkt(100)), PushOutcome::Late);
    assert_eq!(j.push(30001, pkt(30001)), PushOutcome::Accepted);
    assert_eq!(seq_of(&j.pop()), Some(30001));
    assert_eq!(j.stats().resyncs, 0);
    // Three in sequence far behind: the host restarted lower down.
    assert_eq!(j.push(5, pkt(5)), PushOutcome::Late);
    assert_eq!(j.push(6, pkt(6)), PushOutcome::Late);
    assert_eq!(j.push(7, pkt(7)), PushOutcome::Resync);
    assert_eq!(seq_of(&j.pop()), Some(7));
    assert_eq!(j.stats().resyncs, 1);
}

// --- Through the Opus decoder ----------------------------------------------------------------

const FRAME: usize = 240; // 5 ms

/// Encodes `packets` packets of a 440 Hz tone on the channels in `on`, silence elsewhere.
fn encode(config: &OpusConfig, on: &[usize], packets: usize) -> Vec<Vec<u8>> {
    let ch = usize::from(config.channels);
    let mut enc = MultistreamEncoder::new(
        SampleRate::Hz48000,
        ch,
        usize::from(config.streams),
        usize::from(config.coupled_streams),
        config.mapping(),
        Application::Audio,
    )
    .expect("encoder");
    let mut out = Vec::new();
    let mut t = 0usize;
    for _ in 0..packets {
        let mut pcm = vec![0.0f32; FRAME * ch];
        for f in 0..FRAME {
            let v = 0.5 * (2.0 * std::f32::consts::PI * 440.0 * (t + f) as f32 / 48_000.0).sin();
            for &c in on {
                pcm[f * ch + c] = v;
            }
        }
        t += FRAME;
        let mut buf = vec![0u8; 4000];
        let n = enc.encode(&pcm, FRAME, &mut buf).expect("encode");
        out.push(buf[..n].to_vec());
    }
    out
}

fn energy(samples: &[f32], ch: usize, c: usize) -> f32 {
    samples.iter().skip(c).step_by(ch).map(|v| v * v).sum()
}

#[test]
fn stream_reorders_conceals_and_decodes_stereo() {
    let config = OpusConfig::stereo(FRAME as u32).unwrap();
    let packets = encode(&config, &[0, 1], 40);
    let stream = AudioStream::new(
        config,
        JitterConfig {
            target_depth: 4,
            max_depth: 8,
        },
    )
    .unwrap();
    let ch = 2;

    // Nothing pushed yet: silence.
    let mut out = vec![1.0f32; FRAME * ch];
    stream.fill(&mut out);
    assert!(out.iter().all(|&v| v == 0.0));

    // Push with swaps; packet 10 is lost; packet 12 arrives far too late.
    let mut order: Vec<u16> = (0..40).filter(|&s| s != 10 && s != 12).collect();
    order.swap(3, 4);
    order.swap(20, 22);
    let mut decoded = Vec::new();
    let mut pushed = 0;
    while pushed < order.len() {
        // Network delivers two packets per device period; the device takes one packet's worth.
        for _ in 0..2 {
            if let Some(&s) = order.get(pushed) {
                stream.push(s, &packets[s as usize]);
                pushed += 1;
            }
        }
        if pushed > 20 && pushed < 23 {
            assert_eq!(stream.push(12, &packets[12]), PushOutcome::Late);
        }
        stream.fill(&mut out);
        decoded.extend_from_slice(&out);
    }
    for _ in 0..10 {
        stream.fill(&mut out);
        decoded.extend_from_slice(&out);
    }
    assert!(decoded.iter().all(|v| v.is_finite() && v.abs() <= 1.5));
    let st = stream.stats();
    assert!(st.concealed >= 1, "{st:?}");
    assert_eq!(st.late, 1, "{st:?}");
    // The tone came through on both channels.
    assert!(energy(&decoded, ch, 0) > 10.0 && energy(&decoded, ch, 1) > 10.0);
}

#[test]
fn concealment_is_not_silence() {
    let config = OpusConfig::stereo(FRAME as u32).unwrap();
    let packets = encode(&config, &[0, 1], 12);
    // Room for all ten packets at once, so none is skipped as overflow.
    let stream = AudioStream::new(
        config,
        JitterConfig {
            target_depth: 2,
            max_depth: 16,
        },
    )
    .unwrap();
    let mut out = vec![0.0f32; FRAME * 2];
    for s in 0..10u16 {
        if s != 6 {
            stream.push(s, &packets[s as usize]);
        }
    }
    let mut per_packet = Vec::new();
    for _ in 0..9 {
        stream.fill(&mut out);
        per_packet.push(energy(&out, 2, 0));
    }
    // Packet 6 is concealed from the tone before it, so it is not silent.
    assert!(
        per_packet[6] > 1.0,
        "concealed packet energy {}: {per_packet:?}",
        per_packet[6]
    );
    assert_eq!(stream.stats().concealed, 1);
}

#[test]
fn underrun_conceals_briefly_then_goes_silent() {
    let config = OpusConfig::stereo(FRAME as u32).unwrap();
    let packets = encode(&config, &[0, 1], 4);
    let stream = AudioStream::new(
        config,
        JitterConfig {
            target_depth: 2,
            max_depth: 8,
        },
    )
    .unwrap();
    for s in 0..4u16 {
        stream.push(s, &packets[s as usize]);
    }
    let mut out = vec![0.0f32; FRAME * 2];
    for _ in 0..4 {
        stream.fill(&mut out);
    }
    // The buffer is dry: a few concealed packets, then silence.
    let mut silent = 0;
    for _ in 0..8 {
        stream.fill(&mut out);
        if out.iter().all(|&v| v == 0.0) {
            silent += 1;
        }
    }
    assert!(silent >= 4, "{silent} silent periods of 8");
    assert_eq!(stream.stats().underruns, 1);
}

fn surround_keeps_channels(config: OpusConfig) {
    let ch = usize::from(config.channels);
    // Tone on centre (2) and the last channel only.
    let on = [2, ch - 1];
    let packets = encode(&config, &on, 30);
    let stream = AudioStream::new(
        config,
        JitterConfig {
            target_depth: 2,
            max_depth: 8,
        },
    )
    .unwrap();
    let mut decoded = Vec::new();
    let mut out = vec![0.0f32; FRAME * ch];
    for (s, p) in packets.iter().enumerate() {
        stream.push(s as u16, p);
        stream.fill(&mut out);
        decoded.extend_from_slice(&out);
    }
    let e: Vec<f32> = (0..ch).map(|c| energy(&decoded, ch, c)).collect();
    for c in 0..ch {
        if on.contains(&c) {
            assert!(
                e[c] > 10.0,
                "{ch}-channel: channel {c} should carry the tone: {e:?}"
            );
        } else {
            assert!(
                e[c] < e[2] * 0.05,
                "{ch}-channel: channel {c} should be near silent: {e:?}"
            );
        }
    }
}

#[test]
fn surround_51_decodes_each_channel_in_place() {
    surround_keeps_channels(OpusConfig::surround51(FRAME as u32, false).unwrap());
    surround_keeps_channels(OpusConfig::surround51(FRAME as u32, true).unwrap());
}

#[test]
fn surround_71_decodes_each_channel_in_place() {
    surround_keeps_channels(OpusConfig::surround71(FRAME as u32, false).unwrap());
    surround_keeps_channels(OpusConfig::surround71(FRAME as u32, true).unwrap());
}
