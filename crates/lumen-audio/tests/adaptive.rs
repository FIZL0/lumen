//! The adaptive stream under simulated devices and networks: callbacks that pull 10-21 ms at once
//! (as PipeWire and ALSA do), packets arriving with jitter, and a device clock that runs fast or
//! slow against the host's. Time is simulated (no sleeping, no audio device); packets are real
//! Opus, made with opus1's encoder.

use std::time::{Duration, Instant};

use lumen_audio::{
    AdaptiveConfig, AudioStream, JitterBuffer, JitterConfig, OpusConfig, Playout, SAMPLE_RATE,
};
use opus1::multistream::MultistreamEncoder;
use opus1::{Application, SampleRate};

const FRAME: u32 = 240; // 5 ms, Sunshine's low-latency packets

/// A few seconds of a tone, reused round-robin for longer runs (decoding is what costs).
fn packets(config: &OpusConfig, n: usize) -> Vec<Vec<u8>> {
    let ch = usize::from(config.channels);
    let frame = config.frame_samples as usize;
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
    for p in 0..n {
        let pcm: Vec<f32> = (0..frame * ch)
            .map(|i| {
                let t = (p * frame + i / ch) as f32 / 48_000.0;
                0.3 * (2.0 * std::f32::consts::PI * 440.0 * t).sin()
            })
            .collect();
        let mut buf = vec![0u8; 4000];
        let len = enc.encode(&pcm, frame, &mut buf).expect("encode");
        out.push(buf[..len].to_vec());
    }
    out
}

/// A small deterministic random source (xorshift), so every run sees the same network.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// One simulated run.
struct Sim {
    /// Frames the device takes per callback (cycled through, for devices that vary).
    callbacks: Vec<usize>,
    /// Each packet's arrival is delayed by a random amount up to this, in ms.
    jitter_ms: f64,
    /// Packets also arrive in pairs: every second one held back until the next is sent.
    pairs: bool,
    /// How much faster the device clock runs than the host's, in parts per million.
    drift_ppm: f64,
    seconds: f64,
    /// When the device's first callback comes, in ms after the first packet is sent.
    phase_ms: f64,
    seed: u64,
}

impl Default for Sim {
    fn default() -> Self {
        Sim {
            callbacks: vec![960],
            jitter_ms: 0.0,
            pairs: false,
            drift_ppm: 0.0,
            seconds: 20.0,
            phase_ms: 1.7,
            seed: 0x5eed,
        }
    }
}

#[derive(Debug)]
#[allow(dead_code)] // Some fields are only shown in failure messages.
struct Outcome {
    /// Most audio buffered (jitter buffer plus decoded samples) once playback started, in ms.
    /// Before that the buffer may fill up to its maximum, and starts trimmed to its target.
    peak_ms: f64,
    /// When the peak was, in seconds.
    peak_at_s: f64,
    underruns: u64,
    concealed: u64,
    skipped: u64,
    target: JitterConfig,
    /// Mean playback speed over the second half of the run.
    rate: f64,
    jitter: Duration,
    /// Callbacks whose samples were all silence, after playback started.
    silent: usize,
}

impl Sim {
    fn run(&self, stream: &AudioStream, data: &[Vec<u8>]) -> Outcome {
        let ch = stream.channels();
        let t0 = Instant::now();
        let frame_s = f64::from(FRAME) / f64::from(SAMPLE_RATE);
        let mut rng = Rng(self.seed);

        // Arrival time of each packet, in seconds of the local clock; pushed in arrival order.
        let count = (self.seconds / frame_s) as usize;
        let mut arrivals: Vec<(f64, usize)> = (0..count)
            .map(|i| {
                let sent = if self.pairs && i % 2 == 0 {
                    (i + 1) as f64 * frame_s
                } else {
                    i as f64 * frame_s
                };
                (sent + rng.next() * self.jitter_ms / 1000.0, i)
            })
            .collect();
        arrivals.sort_by(|a, b| a.0.total_cmp(&b.0));

        let device_hz = f64::from(SAMPLE_RATE) * (1.0 + self.drift_ppm / 1e6);
        let mut next_cb = self.phase_ms / 1000.0;
        let mut cb_index = 0usize;
        let (mut rate_sum, mut rate_n) = (0.0f64, 0u32);
        let mut out = Vec::new();
        let (mut peak, mut peak_at) = (0.0f64, 0.0f64);
        let mut silent = 0usize;
        let mut heard = false;
        let mut a = 0usize;
        let end = self.seconds - 0.1;
        while next_cb < end {
            // Every packet that arrived before this callback goes in first.
            while a < arrivals.len() && arrivals[a].0 <= next_cb {
                let (at, i) = arrivals[a];
                let seq = (i % 65536) as u16;
                stream.push_at(seq, &data[i % data.len()], t0 + Duration::from_secs_f64(at));
                let ms = stream.buffered().as_secs_f64() * 1000.0;
                if heard && ms > peak {
                    (peak, peak_at) = (ms, at);
                }
                a += 1;
            }
            let frames = self.callbacks[cb_index % self.callbacks.len()];
            cb_index += 1;
            out.resize(frames * ch, 0.0);
            stream.fill(&mut out);
            let quiet = out.iter().all(|&v| v == 0.0);
            heard |= !quiet;
            if heard && quiet {
                silent += 1;
            }
            if next_cb > self.seconds / 2.0 {
                rate_sum += stream.playback_rate();
                rate_n += 1;
            }
            next_cb += frames as f64 / device_hz;
        }
        let st = stream.stats();
        Outcome {
            peak_ms: peak,
            peak_at_s: peak_at,
            underruns: st.underruns,
            concealed: st.concealed,
            skipped: st.skipped,
            target: stream.jitter_config(),
            rate: rate_sum / f64::from(rate_n.max(1)),
            jitter: stream.arrival_jitter(),
            silent,
        }
    }
}

fn adaptive_stream() -> AudioStream {
    AudioStream::adaptive(
        OpusConfig::stereo(FRAME).unwrap(),
        AdaptiveConfig::default(),
    )
    .unwrap()
}

fn check_smooth(name: &str, o: &Outcome) {
    eprintln!("{name}: {o:?}");
    assert_eq!(o.underruns, 0, "{name}: {o:?}");
    assert_eq!(o.concealed, 0, "{name}: {o:?}");
    assert_eq!(o.skipped, 0, "{name}: {o:?}");
    assert_eq!(o.silent, 0, "{name}: {o:?}");
    assert!(o.peak_ms < 40.0, "{name}: {o:?}");
}

fn data() -> Vec<Vec<u8>> {
    packets(&OpusConfig::stereo(FRAME).unwrap(), 50)
}

#[test]
fn fixed_20ms_target_underruns_with_a_20ms_quantum() {
    // The problem this fixes: a 20 ms target with a device that pulls 20 ms at once leaves
    // nothing for the network's jitter or for a device clock that runs a little fast.
    let data = data();
    let fixed =
        || AudioStream::new(OpusConfig::stereo(FRAME).unwrap(), JitterConfig::default()).unwrap();
    // Whether jitter alone hurts depends on where the callbacks fall between packets: try several.
    let glitches: u64 = (0..10)
        .map(|p| {
            let sim = Sim {
                jitter_ms: 6.0,
                seconds: 5.0,
                phase_ms: f64::from(p) * 0.5,
                ..Sim::default()
            };
            let o = sim.run(&fixed(), &data);
            eprintln!("fixed, jitter, phase {p}: {o:?}");
            o.underruns + o.concealed
        })
        .sum();
    assert!(glitches > 0);
    let drift = Sim {
        jitter_ms: 3.0,
        drift_ppm: 500.0,
        seconds: 30.0,
        ..Sim::default()
    };
    let o = drift.run(&fixed(), &data);
    eprintln!("fixed, drift: {o:?}");
    assert!(o.underruns > 0, "{o:?}");
}

#[test]
fn quantum_of_960_frames_with_more_jitter() {
    // The jitter the fixed buffer could not take: the target grows to cover it. (20 ms + 6 ms +
    // one packet of margin is about what fits under 40 ms: at 8 ms the start, before the level
    // settles, touches 40 ms.)
    let sim = Sim {
        jitter_ms: 6.0,
        seconds: 10.0,
        ..Sim::default()
    };
    let o = sim.run(&adaptive_stream(), &data());
    check_smooth("960, 6 ms", &o);
    assert!(o.target.target_depth >= 6, "{o:?}");
}

#[test]
fn quantum_of_960_frames_with_jitter() {
    let sim = Sim {
        jitter_ms: 4.0,
        ..Sim::default()
    };
    check_smooth("960", &sim.run(&adaptive_stream(), &data()));
}

#[test]
fn any_callback_phase_plays_smoothly() {
    // The same, wherever the device's callbacks fall between packets.
    let data = data();
    for p in 0..10 {
        let sim = Sim {
            jitter_ms: 4.0,
            seconds: 5.0,
            phase_ms: f64::from(p) * 0.5,
            ..Sim::default()
        };
        check_smooth(&format!("phase {p}"), &sim.run(&adaptive_stream(), &data));
    }
}

#[test]
fn quantum_of_1024_frames_with_jitter() {
    // PipeWire's default quantum: 21.3 ms, not a whole number of packets.
    let sim = Sim {
        callbacks: vec![1024],
        jitter_ms: 4.0,
        ..Sim::default()
    };
    let o = sim.run(&adaptive_stream(), &data());
    check_smooth("1024", &o);
    assert!(o.target.target_depth >= 6, "{o:?}");
}

#[test]
fn small_callbacks_with_more_jitter() {
    let sim = Sim {
        callbacks: vec![480],
        jitter_ms: 10.0,
        ..Sim::default()
    };
    let o = sim.run(&adaptive_stream(), &data());
    check_smooth("480", &o);
    assert!(o.jitter >= Duration::from_millis(8), "{o:?}");
}

#[test]
fn uneven_callbacks_and_paired_packets() {
    // ALSA periods that vary, and Wi-Fi handing packets over two at a time.
    let sim = Sim {
        callbacks: vec![256, 768, 512, 768],
        jitter_ms: 2.0,
        pairs: true,
        ..Sim::default()
    };
    check_smooth("uneven", &sim.run(&adaptive_stream(), &data()));
}

#[test]
fn fast_device_clock_is_followed_without_skipping() {
    // 500 ppm over 60 s is 30 ms the device plays more than the host sends.
    let sim = Sim {
        jitter_ms: 3.0,
        drift_ppm: 500.0,
        seconds: 60.0,
        ..Sim::default()
    };
    let o = sim.run(&adaptive_stream(), &data());
    check_smooth("fast device", &o);
    assert!(o.rate < 1.0, "{o:?}");
}

#[test]
fn slow_device_clock_is_followed_without_skipping() {
    let sim = Sim {
        callbacks: vec![1024],
        jitter_ms: 3.0,
        drift_ppm: -500.0,
        seconds: 60.0,
        ..Sim::default()
    };
    let o = sim.run(&adaptive_stream(), &data());
    check_smooth("slow device", &o);
    assert!(o.rate > 1.0, "{o:?}");
}

#[test]
fn start_trim_never_drops_audio_after_playback_began() {
    let mut j = JitterBuffer::new(JitterConfig {
        target_depth: 2,
        max_depth: 8,
    });
    for s in 0..5u16 {
        j.push(s, vec![s as u8]);
    }
    // Before the first playback the oldest go: nothing was heard yet.
    assert_eq!(j.trim_to(2), 3);
    assert_eq!(j.pop(), Playout::Packet(vec![3]));
    assert_eq!(j.pop(), Playout::Packet(vec![4]));
    assert_eq!(j.pop(), Playout::Underrun);
    // Rebuffering after an underrun keeps every packet, in sequence.
    for s in 5..10u16 {
        j.push(s, vec![s as u8]);
    }
    assert_eq!(j.trim_to(2), 0);
    for s in 5..10u8 {
        assert_eq!(j.pop(), Playout::Packet(vec![s]));
    }
    let st = j.stats();
    assert_eq!((st.trimmed, st.skipped), (3, 0), "{st:?}");
}
