//! The audio path between the network and the output device: packets go in on one side, samples
//! come out on the other, through the jitter buffer and the Opus decoder.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::adaptive::{
    AdaptiveConfig, ArrivalJitter, CallbackSize, DriftControl, margin_frames, target_for,
};
use crate::jitter::{JitterBuffer, JitterConfig, JitterStats, Playout, PushOutcome};
use crate::resample::RateReader;
use crate::{AudioError, OpusConfig, OpusDecoder, SAMPLE_RATE};

/// How many packet durations to conceal after the buffer runs dry before going silent.
const CONCEAL_AFTER_UNDERRUN: u32 = 3;

/// Device callbacks an adaptive stream sees before its first playback.
const WARM_UP_CALLBACKS: usize = 8;
/// Packets an adaptive stream sees before its first playback, as stream time. Started on a few
/// packets' worth of arrival times, the jitter estimate is too small and the earliest arrival not
/// yet seen, so the level overshoots once on-time packets come; this costs half a second of
/// silence once, at the start of the stream.
const WARM_UP_ARRIVALS: Duration = Duration::from_millis(500);

/// What the adaptive stream keeps to size its buffer and follow drift.
struct Adaptive {
    config: AdaptiveConfig,
    arrivals: ArrivalJitter,
    callbacks: CallbackSize,
    drift: DriftControl,
}

struct State {
    jitter: JitterBuffer,
    decoder: OpusDecoder,
    /// Decoded samples not yet handed to the device.
    pending: VecDeque<f32>,
    /// Read position into `pending`, moving at the drift-corrected speed.
    reader: RateReader,
    /// Concealed packets in a row since the buffer ran dry.
    conceal_run: u32,
    /// True once a real packet has been decoded (nothing to conceal before that).
    started: bool,
    /// Set for a stream made with [`AudioStream::adaptive`].
    adaptive: Option<Adaptive>,
}

/// Shared between the network thread ([`AudioStream::push`]) and the device callback
/// ([`AudioStream::fill`]).
pub struct AudioStream {
    config: OpusConfig,
    state: Mutex<State>,
}

impl AudioStream {
    /// A stream with a fixed jitter buffer size.
    pub fn new(config: OpusConfig, jitter: JitterConfig) -> Result<Self, AudioError> {
        Self::build(config, jitter, None)
    }

    /// A stream that sizes its jitter buffer to the output device's callback size and the
    /// measured packet arrival jitter, and follows clock drift between host and device by playing
    /// a fraction of a percent faster or slower. Use this one for playback.
    pub fn adaptive(config: OpusConfig, limits: AdaptiveConfig) -> Result<Self, AudioError> {
        // Until the first callback says otherwise, assume one packet per callback.
        let jitter = target_for(&limits, config.frame_samples, 0, Duration::ZERO);
        let adaptive = Adaptive {
            config: limits,
            arrivals: ArrivalJitter::default(),
            callbacks: CallbackSize::default(),
            drift: DriftControl::new(
                limits.max_rate_change,
                margin_frames(&limits, config.frame_samples),
                config.frame_samples,
            ),
        };
        Self::build(config, jitter, Some(adaptive))
    }

    fn build(
        config: OpusConfig,
        jitter: JitterConfig,
        adaptive: Option<Adaptive>,
    ) -> Result<Self, AudioError> {
        Ok(AudioStream {
            config,
            state: Mutex::new(State {
                jitter: JitterBuffer::new(jitter),
                decoder: OpusDecoder::new(config)?,
                pending: VecDeque::new(),
                reader: RateReader::default(),
                conceal_run: 0,
                started: false,
                adaptive,
            }),
        })
    }

    fn frame_duration(&self) -> Duration {
        Duration::from_nanos(
            u64::from(self.config.frame_samples) * 1_000_000_000 / u64::from(SAMPLE_RATE),
        )
    }

    pub fn config(&self) -> OpusConfig {
        self.config
    }

    /// Output channels of [`AudioStream::fill`].
    pub fn channels(&self) -> usize {
        usize::from(self.config.channels)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        // A panic while holding the lock leaves plain data behind; keep going.
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Hands over one Opus packet with its RTP sequence number.
    pub fn push(&self, seq: u16, payload: &[u8]) -> PushOutcome {
        self.push_at(seq, payload, Instant::now())
    }

    /// [`AudioStream::push`] for a packet that arrived at `at` (arrival times feed the jitter
    /// estimate of an adaptive stream).
    pub fn push_at(&self, seq: u16, payload: &[u8], at: Instant) -> PushOutcome {
        let frame = self.frame_duration();
        let mut guard = self.lock();
        let s = &mut *guard;
        let outcome = s.jitter.push(seq, payload.to_vec());
        if let Some(a) = &mut s.adaptive {
            if outcome == PushOutcome::Resync {
                a.arrivals.reset();
            }
            a.arrivals.record(seq, at, frame);
        }
        outcome
    }

    pub fn stats(&self) -> JitterStats {
        self.lock().jitter.stats()
    }

    /// The jitter buffer's current target and maximum depth.
    pub fn jitter_config(&self) -> JitterConfig {
        self.lock().jitter.config()
    }

    /// Audio waiting to be played: packets held in the jitter buffer and decoded samples not yet
    /// handed to the device. Packets still on their way do not count (a gap before an early packet
    /// is not audio held).
    pub fn buffered(&self) -> Duration {
        let s = self.lock();
        let frames = s.jitter.len() as f64 * f64::from(self.config.frame_samples)
            + s.reader.remaining(s.pending.len() / self.channels());
        Duration::from_secs_f64(frames.max(0.0) / f64::from(SAMPLE_RATE))
    }

    /// The measured spread of packet arrival delays (adaptive streams; zero otherwise).
    pub fn arrival_jitter(&self) -> Duration {
        self.lock()
            .adaptive
            .as_ref()
            .map_or(Duration::ZERO, |a| a.arrivals.spread())
    }

    /// Frames of input played per frame of output: 1 except while following clock drift.
    pub fn playback_rate(&self) -> f64 {
        self.lock()
            .adaptive
            .as_ref()
            .map_or(1.0, |a| a.drift.rate())
    }

    /// Fills `out` with interleaved samples ([`AudioStream::channels`] per frame): decoded audio,
    /// concealment for lost packets, and silence while buffering.
    pub fn fill(&self, out: &mut [f32]) {
        let mut guard = self.lock();
        let s = &mut *guard;
        fn append(pending: &mut VecDeque<f32>, pcm: Result<&[f32], AudioError>) -> bool {
            match pcm {
                Ok(pcm) => {
                    pending.extend(pcm);
                    true
                }
                Err(e) => {
                    tracing::debug!("audio decode failed: {e}");
                    false
                }
            }
        }
        let ch = self.channels();
        let frame = self.config.frame_samples;
        let out_frames = out.len() / ch;
        let mut warming_up = false;
        let rate = match &mut s.adaptive {
            Some(a) => {
                a.callbacks.record(out_frames);
                let mut jitter = a.arrivals.spread();
                if !s.jitter.is_playing() {
                    // When the newest packet came late, on-time packets after it will catch up
                    // that much: start lower by as much, or the level overshoots once playing.
                    jitter = jitter.saturating_sub(a.arrivals.lateness());
                }
                let want = target_for(&a.config, frame, a.callbacks.frames(), jitter);
                if want != s.jitter.config() {
                    s.jitter.set_config(want);
                }
                // Start at the target, not above it: a large callback finds the buffer up to a
                // callback's worth over, which would otherwise stay as latency. (Only before the
                // first playback; a restart after an underrun keeps every packet.)
                s.jitter.trim_to(want.target_depth);
                // The first playback waits for a few callbacks, so a device whose callback sizes
                // vary does not start on a target sized for its smallest one, and for enough
                // packets to know their jitter.
                warming_up = !s.started
                    && (a.callbacks.count() < WARM_UP_CALLBACKS
                        || a.arrivals.stream_time(self.frame_duration()) < WARM_UP_ARRIVALS);
                a.drift.rate()
            }
            None => 1.0,
        };
        let needed = if warming_up {
            0
        } else {
            s.reader.needed(out_frames, rate)
        };
        while s.pending.len() / ch < needed {
            let more = match s.jitter.pop() {
                Playout::Packet(p) => {
                    s.conceal_run = 0;
                    s.started = true;
                    let ok = append(&mut s.pending, s.decoder.decode(&p));
                    // A packet that does not decode is concealed instead.
                    ok || append(&mut s.pending, s.decoder.conceal())
                }
                Playout::Missing => append(&mut s.pending, s.decoder.conceal()),
                Playout::Underrun | Playout::Buffering => {
                    s.started && s.conceal_run < CONCEAL_AFTER_UNDERRUN && {
                        s.conceal_run += 1;
                        append(&mut s.pending, s.decoder.conceal())
                    }
                }
            };
            if !more {
                break;
            }
        }
        let n = s.reader.read(&mut s.pending, ch, out, rate);
        out[n..].fill(0.0);
        if let Some(a) = &mut s.adaptive {
            if s.jitter.is_playing() {
                // The level just after a callback, counting only packets ready in a row.
                let level = f64::from(s.jitter.ready()) * f64::from(frame)
                    + s.reader.remaining(s.pending.len() / ch);
                a.drift.observe(level, out_frames);
            } else {
                a.drift.restart_window();
            }
        }
    }

    /// Drops buffered packets and decoder state (the host restarted the stream).
    pub fn reset(&self) {
        let mut s = self.lock();
        s.jitter.clear();
        s.decoder.reset();
        s.pending.clear();
        s.reader.reset();
        s.conceal_run = 0;
        s.started = false;
        if let Some(a) = &mut s.adaptive {
            a.arrivals.reset();
            a.drift.reset();
        }
    }
}
