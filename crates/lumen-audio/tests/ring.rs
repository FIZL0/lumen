//! The PCM ring and the feeder thread: one thread pushes, another drains, nothing is lost or
//! reordered. No audio device is needed.

use std::sync::Arc;
use std::time::{Duration, Instant};

use lumen_audio::ring::{Feeder, PcmRing};
use lumen_audio::{AudioStream, JitterConfig, OpusConfig};
use opus1::multistream::MultistreamEncoder;
use opus1::{Application, SampleRate};

#[test]
fn ring_keeps_order_and_loses_nothing_across_threads() {
    const TOTAL: usize = 200_000;
    let ring = Arc::new(PcmRing::new(1000));
    let producer = {
        let ring = ring.clone();
        std::thread::spawn(move || {
            let mut next = 0usize;
            while next < TOTAL {
                let end = (next + 37).min(TOTAL);
                let block: Vec<f32> = (next..end).map(|i| i as f32).collect();
                let n = ring.push(&block);
                next += n;
                if n == 0 {
                    std::thread::yield_now();
                }
            }
        })
    };
    let mut got = 0usize;
    let mut buf = [0.0f32; 53];
    let deadline = Instant::now() + Duration::from_secs(20);
    while got < TOTAL {
        assert!(Instant::now() < deadline, "stalled at {got}");
        let n = ring.pop(&mut buf);
        for (i, v) in buf[..n].iter().enumerate() {
            assert_eq!(*v, (got + i) as f32, "sample {} out of order", got + i);
        }
        got += n;
    }
    producer.join().unwrap();
    assert!(ring.is_empty());
}

#[test]
fn full_ring_refuses_extra_samples() {
    let ring = PcmRing::new(4);
    assert_eq!(ring.push(&[1.0, 2.0, 3.0, 4.0, 5.0]), 4);
    let mut out = [0.0; 8];
    assert_eq!(ring.pop(&mut out), 4);
    assert_eq!(&out[..4], &[1.0, 2.0, 3.0, 4.0]);
}

#[test]
fn feeder_read_gives_silence_when_nothing_is_ready() {
    let config = OpusConfig::stereo(240).unwrap();
    let stream = Arc::new(AudioStream::new(config, JitterConfig::default()).unwrap());
    let feeder = Feeder::start(stream);
    let mut out = vec![1.0f32; 480 * 2];
    feeder.read(&mut out);
    assert!(out.iter().all(|v| *v == 0.0));
}

const FRAME: u32 = 240;

fn encode(config: &OpusConfig, packets: usize) -> Vec<Vec<u8>> {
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
    let mut t = 0usize;
    (0..packets)
        .map(|_| {
            let mut pcm = vec![0.0f32; FRAME as usize * ch];
            for f in 0..FRAME as usize {
                let v = (2.0 * std::f32::consts::PI * 440.0 * (t + f) as f32 / 48000.0).sin() * 0.5;
                for c in 0..ch {
                    pcm[f * ch + c] = v;
                }
            }
            t += FRAME as usize;
            let mut out = vec![0u8; 1500];
            let n = enc.encode(&pcm, FRAME as usize, &mut out).expect("encode");
            out.truncate(n);
            out
        })
        .collect()
}

#[test]
fn feeder_decodes_pushed_packets_into_the_ring_in_order() {
    const PACKETS: usize = 400;
    let config = OpusConfig::stereo(FRAME).unwrap();
    let packets = encode(&config, PACKETS);
    let stream = Arc::new(
        AudioStream::new(
            config,
            JitterConfig {
                target_depth: 2,
                max_depth: 1000,
            },
        )
        .unwrap(),
    );
    let feeder = Feeder::start(stream.clone());
    let pusher = {
        let stream = stream.clone();
        std::thread::spawn(move || {
            for (i, p) in packets.iter().enumerate() {
                stream.push(i as u16, p);
                std::thread::sleep(Duration::from_micros(300));
            }
        })
    };
    // Drain like a device callback would, until all the tone has come out.
    let mut tone: Vec<f32> = Vec::new();
    let mut buf = vec![0.0f32; 480 * 2];
    let deadline = Instant::now() + Duration::from_secs(20);
    while tone.len() < PACKETS * FRAME as usize * 2 {
        assert!(Instant::now() < deadline, "got {} samples", tone.len());
        let have = feeder.ring().len().min(480);
        if have == 0 {
            std::thread::sleep(Duration::from_millis(1));
            continue;
        }
        let n = feeder.ring().pop(&mut buf[..have]);
        tone.extend_from_slice(&buf[..n]);
        // Faster than real time, but slower than the pusher, so the jitter buffer never runs dry.
        std::thread::sleep(Duration::from_millis(1));
    }
    pusher.join().unwrap();
    // Leading silence while buffering is fine; after the tone starts there is no gap: the left
    // channel crosses zero upward about 440 times a second, evenly.
    let left: Vec<f32> = tone.iter().step_by(2).copied().collect();
    let first = left.iter().position(|v| v.abs() > 0.01).expect("tone");
    let mut crossings = Vec::new();
    for i in first.max(1)..left.len() {
        if left[i - 1] < 0.0 && left[i] >= 0.0 {
            crossings.push(i);
        }
    }
    assert!(crossings.len() > 10, "{} crossings", crossings.len());
    let period = 48000.0 / 440.0;
    for w in crossings.windows(2) {
        let d = (w[1] - w[0]) as f32;
        assert!((d - period).abs() < 3.0, "period {d}: gap or reorder in the tone");
    }
}
