//! Keeps the work of playback off the device callback. A feeder thread runs the jitter buffer and the
//! Opus decoder ([`AudioStream::fill`]) and writes PCM into a lock-free ring; the device callback
//! only copies samples out of it ([`Feeder::read`]). The callback takes no lock and allocates
//! nothing, so a network thread pushing packets can never make it wait.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::AudioStream;

/// A single-producer, single-consumer ring of `f32` samples. One thread calls [`PcmRing::push`],
/// another [`PcmRing::pop`]; neither blocks the other.
pub struct PcmRing {
    /// Samples stored as bits, so no `unsafe` is needed.
    buf: Box<[AtomicU32]>,
    /// Total samples ever written / read (wrapping counters; index is `n % len`).
    head: AtomicUsize,
    tail: AtomicUsize,
}

impl PcmRing {
    pub fn new(capacity: usize) -> Self {
        assert!(capacity > 0);
        PcmRing {
            buf: (0..capacity).map(|_| AtomicU32::new(0)).collect(),
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
        }
    }

    pub fn capacity(&self) -> usize {
        self.buf.len()
    }

    /// Samples waiting to be read.
    pub fn len(&self) -> usize {
        self.head
            .load(Ordering::Acquire)
            .wrapping_sub(self.tail.load(Ordering::Acquire))
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Writes as many of `samples` as fit and returns how many. Producer side only.
    pub fn push(&self, samples: &[f32]) -> usize {
        let head = self.head.load(Ordering::Relaxed);
        let tail = self.tail.load(Ordering::Acquire);
        let free = self.buf.len() - head.wrapping_sub(tail);
        let n = samples.len().min(free);
        for (i, s) in samples[..n].iter().enumerate() {
            self.buf[head.wrapping_add(i) % self.buf.len()].store(s.to_bits(), Ordering::Relaxed);
        }
        self.head.store(head.wrapping_add(n), Ordering::Release);
        n
    }

    /// Reads up to `out.len()` samples and returns how many. Consumer side only.
    pub fn pop(&self, out: &mut [f32]) -> usize {
        let tail = self.tail.load(Ordering::Relaxed);
        let head = self.head.load(Ordering::Acquire);
        let n = out.len().min(head.wrapping_sub(tail));
        for (i, o) in out[..n].iter_mut().enumerate() {
            *o = f32::from_bits(
                self.buf[tail.wrapping_add(i) % self.buf.len()].load(Ordering::Relaxed),
            );
        }
        self.tail.store(tail.wrapping_add(n), Ordering::Release);
        n
    }
}

/// Largest callback, in frames, the feeder sizes its work for.
const MAX_CALLBACK_FRAMES: usize = 8192;

struct Shared {
    ring: PcmRing,
    stop: AtomicBool,
    /// Frames of the latest device callback (0 before the first).
    callback_frames: AtomicUsize,
    /// Samples the callback asked for and the ring could not give.
    short: AtomicUsize,
}

/// The feeder thread and the ring it fills. Dropping it stops the thread.
pub struct Feeder {
    shared: Arc<Shared>,
    channels: usize,
    thread: Option<JoinHandle<()>>,
}

impl Feeder {
    /// Starts a feeder thread for `stream`.
    pub fn start(stream: Arc<AudioStream>) -> Self {
        let channels = stream.channels();
        let shared = Arc::new(Shared {
            ring: PcmRing::new(4 * MAX_CALLBACK_FRAMES * channels),
            stop: AtomicBool::new(false),
            callback_frames: AtomicUsize::new(0),
            short: AtomicUsize::new(0),
        });
        let worker = shared.clone();
        let thread = std::thread::Builder::new()
            .name("lumen-audio-feeder".into())
            .spawn(move || feed(&stream, &worker))
            .map_err(|e| tracing::error!("audio feeder thread did not start: {e}"))
            .ok();
        Feeder {
            shared,
            channels,
            thread,
        }
    }

    /// For the device callback: copies samples into `out` (interleaved, the stream's channel
    /// count), silence for what the feeder has not yet made. No lock, no allocation.
    pub fn read(&self, out: &mut [f32]) {
        let frames = out.len() / self.channels;
        self.shared.callback_frames.store(frames, Ordering::Relaxed);
        let n = self.shared.ring.pop(out);
        if n < out.len() {
            self.shared.short.fetch_add(out.len() - n, Ordering::Relaxed);
            out[n..].fill(0.0);
        }
    }

    /// Samples the callback found missing so far (the feeder fell behind).
    pub fn shortfall(&self) -> usize {
        self.shared.short.load(Ordering::Relaxed)
    }

    /// The ring, for tests and meters.
    pub fn ring(&self) -> &PcmRing {
        &self.shared.ring
    }
}

impl Drop for Feeder {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Release);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Keeps the ring two callbacks full, by running the stream a callback's worth at a time.
fn feed(stream: &AudioStream, shared: &Shared) {
    let ch = stream.channels();
    let default_frames = stream.config().frame_samples as usize;
    let mut chunk: Vec<f32> = Vec::new();
    while !shared.stop.load(Ordering::Acquire) {
        let seen = shared.callback_frames.load(Ordering::Relaxed);
        let frames = if seen == 0 { default_frames } else { seen }.clamp(1, MAX_CALLBACK_FRAMES);
        if shared.ring.len() / ch < 2 * frames {
            chunk.resize(frames * ch, 0.0);
            stream.fill(&mut chunk);
            shared.ring.push(&chunk);
        } else {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}
