//! Plays a 440 Hz tone through lumen_audio::AudioOutput for N seconds with warn logs on stderr.
//! The caller pauses this process (SIGSTOP/SIGCONT) to force device underruns.
use std::sync::Arc;
use std::time::{Duration, Instant};

use lumen_audio::{AudioOutput, AudioStream, JitterConfig, OpusConfig};
use opus1::multistream::MultistreamEncoder;
use opus1::{Application, SampleRate};

const FRAME: usize = 240;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .with_writer(std::io::stderr)
        .init();
    let secs: u64 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(12);
    let config = OpusConfig::stereo(FRAME as u32).unwrap();
    let stream = Arc::new(AudioStream::new(config, JitterConfig::default()).unwrap());
    let output = AudioOutput::open(stream.clone()).expect("open output");
    eprintln!("REPRO output {} ch, buffer {:?}", output.channels(), output.buffer_frames());
    let mut enc = MultistreamEncoder::new(
        SampleRate::Hz48000, 2, 1, 1, config.mapping(), Application::Audio,
    )
    .unwrap();
    let mut buf = vec![0u8; 4000];
    let mut start = Instant::now();
    let mut sent: u64 = 0;
    let end = Instant::now() + Duration::from_secs(secs);
    let mut seq: u16 = 0;
    while Instant::now() < end {
        let mut pcm = vec![0.0f32; FRAME * 2];
        for f in 0..FRAME {
            let t = (sent as usize * FRAME + f) as f32 / 48_000.0;
            let v = 0.05 * (2.0 * std::f32::consts::PI * 440.0 * t).sin();
            pcm[2 * f] = v;
            pcm[2 * f + 1] = v;
        }
        let n = enc.encode(&pcm, FRAME, &mut buf).unwrap();
        stream.push(seq, &buf[..n]);
        seq = seq.wrapping_add(1);
        sent += 1;
        let due = start + Duration::from_micros(5000 * sent);
        let now = Instant::now();
        if now > due + Duration::from_millis(100) {
            // Paused from outside: restart pacing rather than burst.
            start = now;
            sent = 0;
            continue;
        }
        std::thread::sleep(due.saturating_duration_since(now));
    }
    eprintln!("REPRO end, jitter {:?}", stream.stats());
}
