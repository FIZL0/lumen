//! Plays a two-second 440 Hz tone through the default output device, sent as 5 ms Opus packets
//! through the jitter buffer as if from a host. A check for a person (no host needed):
//!
//!     cargo run -p lumen-audio --example play_tone            # stereo
//!     cargo run -p lumen-audio --example play_tone -- 6       # 5.1 (downmixed on a stereo device)
//!     cargo run -p lumen-audio --example play_tone -- 2 --silent   # opens the device, plays silence
//!
//! It prints the device setup and the jitter buffer's counters at the end.

use std::sync::Arc;
use std::time::{Duration, Instant};

use lumen_audio::{AudioOutput, AudioStream, JitterConfig, OpusConfig};
use opus1::multistream::MultistreamEncoder;
use opus1::{Application, SampleRate};

const FRAME: usize = 240;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let channels: u8 = args.first().and_then(|a| a.parse().ok()).unwrap_or(2);
    let silent = args.iter().any(|a| a == "--silent");
    let config = match channels {
        6 => OpusConfig::surround51(FRAME as u32, false),
        8 => OpusConfig::surround71(FRAME as u32, false),
        _ => OpusConfig::stereo(FRAME as u32),
    }
    .expect("layout");
    let ch = usize::from(config.channels);
    let stream = Arc::new(AudioStream::new(config, JitterConfig::default()).expect("stream"));
    let output = AudioOutput::open(stream.clone()).expect("open output");
    println!(
        "output: {} channels, device buffer {:?} frames, jitter target {:?}",
        output.channels(),
        output.buffer_frames(),
        JitterConfig::default()
    );

    let mut enc = MultistreamEncoder::new(
        SampleRate::Hz48000,
        ch,
        usize::from(config.streams),
        usize::from(config.coupled_streams),
        config.mapping(),
        Application::Audio,
    )
    .expect("encoder");
    let amplitude = if silent { 0.0 } else { 0.2 };
    let start = Instant::now();
    let mut buf = vec![0u8; 4000];
    for seq in 0..400u16 {
        let mut pcm = vec![0.0f32; FRAME * ch];
        for f in 0..FRAME {
            let t = (usize::from(seq) * FRAME + f) as f32 / 48_000.0;
            let v = amplitude * (2.0 * std::f32::consts::PI * 440.0 * t).sin();
            for c in 0..ch {
                pcm[f * ch + c] = v;
            }
        }
        let n = enc.encode(&pcm, FRAME, &mut buf).expect("encode");
        stream.push(seq, &buf[..n]);
        // Pace like a host: one packet every 5 ms.
        let due = start + Duration::from_micros(5000 * (u64::from(seq) + 1));
        std::thread::sleep(due.saturating_duration_since(Instant::now()));
    }
    std::thread::sleep(Duration::from_millis(100));
    println!("jitter buffer: {:?}", stream.stats());
}
