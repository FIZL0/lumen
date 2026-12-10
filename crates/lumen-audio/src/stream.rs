//! The audio path between the network and the output device: packets go in on one side, samples
//! come out on the other, through the jitter buffer and the Opus decoder.

use std::collections::VecDeque;
use std::sync::Mutex;

use crate::jitter::{JitterBuffer, JitterConfig, JitterStats, Playout, PushOutcome};
use crate::{AudioError, OpusConfig, OpusDecoder};

/// How many packet durations to conceal after the buffer runs dry before going silent.
const CONCEAL_AFTER_UNDERRUN: u32 = 3;

struct State {
    jitter: JitterBuffer,
    decoder: OpusDecoder,
    /// Decoded samples not yet handed to the device.
    pending: VecDeque<f32>,
    /// Concealed packets in a row since the buffer ran dry.
    conceal_run: u32,
    /// True once a real packet has been decoded (nothing to conceal before that).
    started: bool,
}

/// Shared between the network thread ([`AudioStream::push`]) and the device callback
/// ([`AudioStream::fill`]).
pub struct AudioStream {
    config: OpusConfig,
    state: Mutex<State>,
}

impl AudioStream {
    pub fn new(config: OpusConfig, jitter: JitterConfig) -> Result<Self, AudioError> {
        Ok(AudioStream {
            config,
            state: Mutex::new(State {
                jitter: JitterBuffer::new(jitter),
                decoder: OpusDecoder::new(config)?,
                pending: VecDeque::new(),
                conceal_run: 0,
                started: false,
            }),
        })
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
        self.lock().jitter.push(seq, payload.to_vec())
    }

    pub fn stats(&self) -> JitterStats {
        self.lock().jitter.stats()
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
        while s.pending.len() < out.len() {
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
        let n = s.pending.len().min(out.len());
        for (o, v) in out.iter_mut().zip(s.pending.drain(..n)) {
            *o = v;
        }
        out[n..].fill(0.0);
    }

    /// Drops buffered packets and decoder state (the host restarted the stream).
    pub fn reset(&self) {
        let mut s = self.lock();
        s.jitter.clear();
        s.decoder.reset();
        s.pending.clear();
        s.conceal_run = 0;
        s.started = false;
    }
}
