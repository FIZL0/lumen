//! Playback through the system's default output device (cpal).
//!
//! A supervisor thread owns the device stream. When the device's errors show the stream is stuck
//! (see [`crate::recovery`]), it drops the stream and opens a new one on the default device, while
//! the feeder thread and its ring of decoded samples carry on. It does the same when an interruption
//! by the system ends (iOS, see [`crate::interruption`]).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{
    FromSample, SampleFormat, SizedSample, StreamConfig, StreamError, SupportedBufferSize,
    SupportedStreamConfigRange,
};

use crate::interruption::{Interruption, Pulse, SILENT_AFTER};
use crate::mix::remix;
use crate::recovery::{ErrorGate, ErrorKind};
use crate::ring::Feeder;
use crate::{AudioError, AudioStream, SAMPLE_RATE};

/// The device's period in packets. cpal's ALSA backend makes the device buffer two periods, so
/// four 5 ms packets give 20 ms periods in a 40 ms buffer: about one PipeWire quantum per period,
/// which holds up when the machine is busy. One packet (5 ms, in a 10 ms buffer) underran within
/// seconds on PipeWire.
const DEVICE_PERIOD_PACKETS: u32 = 4;
/// Least time between two reopens, and between two tries when the device does not open.
const REOPEN_BACKOFF: Duration = Duration::from_secs(1);

enum Msg {
    Stop,
    Reopen,
    Interruption(Interruption),
}

/// A running output stream; audio plays until it is dropped.
pub struct AudioOutput {
    tx: Sender<Msg>,
    thread: Option<JoinHandle<()>>,
    channels: u16,
    buffer_frames: Option<u32>,
}

impl AudioOutput {
    /// Opens the default output device and plays `stream` through it. The device runs at 48 kHz
    /// with the stream's channel count when it can, stereo otherwise (surround is downmixed), and
    /// with a period of [`DEVICE_PERIOD_PACKETS`] packets when the device allows it. A stream that
    /// gets stuck is reopened by itself.
    pub fn open(stream: Arc<AudioStream>) -> Result<Self, AudioError> {
        let (tx, rx) = mpsc::channel();
        let (ready_tx, ready_rx) = mpsc::sync_channel(1);
        let supervisor_tx = tx.clone();
        let thread = std::thread::Builder::new()
            .name("lumen-audio-output".into())
            .spawn(move || supervise(stream, supervisor_tx, rx, ready_tx))
            .map_err(|e| AudioError::Device(format!("audio output thread did not start: {e}")))?;
        match ready_rx.recv() {
            Ok(Ok(opened)) => Ok(AudioOutput {
                tx,
                thread: Some(thread),
                channels: opened.channels,
                buffer_frames: opened.buffer_frames,
            }),
            Ok(Err(e)) => {
                let _ = thread.join();
                Err(e)
            }
            Err(_) => {
                let _ = thread.join();
                Err(AudioError::Device("audio output thread ended".into()))
            }
        }
    }

    /// Channels the device plays.
    pub fn channels(&self) -> u16 {
        self.channels
    }

    /// Device period in frames, when a fixed size could be set.
    pub fn buffer_frames(&self) -> Option<u32> {
        self.buffer_frames
    }
}

impl Drop for AudioOutput {
    fn drop(&mut self) {
        let _ = self.tx.send(Msg::Stop);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        // The device stream is gone with the thread; let other apps' sound resume (iOS).
        crate::session::release();
    }
}

struct Opened {
    stream: cpal::Stream,
    channels: u16,
    buffer_frames: Option<u32>,
}

#[derive(Clone, Copy)]
struct OpenedInfo {
    channels: u16,
    buffer_frames: Option<u32>,
}

/// The supervisor thread: opens the device stream, reports how it went, then reopens it whenever
/// the error callback asks or an interruption ends, until told to stop.
fn supervise(
    stream: Arc<AudioStream>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    ready: mpsc::SyncSender<Result<OpenedInfo, AudioError>>,
) {
    let gate = Arc::new(Mutex::new(ErrorGate::new()));
    let feeder = Arc::new(Feeder::start(stream.clone()));
    let callbacks = Arc::new(AtomicU64::new(0));
    let interruptions = tx.clone();
    let _watch = crate::session::watch(move |event| {
        let _ = interruptions.send(Msg::Interruption(event));
    });
    let mut pulse = Pulse::new(Instant::now());
    let mut current = match open_device(&stream, &feeder, &callbacks, &gate, &tx) {
        Ok(opened) => {
            let _ = ready.send(Ok(OpenedInfo {
                channels: opened.channels,
                buffer_frames: opened.buffer_frames,
            }));
            Some(opened.stream)
        }
        Err(e) => {
            let _ = ready.send(Err(e));
            return;
        }
    };
    drop(ready);
    let mut last_open = Instant::now();

    loop {
        let msg = rx.recv_timeout(SILENT_AFTER);
        match pulse.check(callbacks.load(Ordering::Relaxed), Instant::now()) {
            Some(true) => tracing::info!("audio output is running"),
            Some(false) => tracing::info!("audio output has stopped running"),
            None => {}
        }
        match msg {
            Ok(Msg::Stop) | Err(RecvTimeoutError::Disconnected) => return,
            Ok(Msg::Reopen) => tracing::info!("audio output stuck; reopening the device"),
            Ok(Msg::Interruption(event)) => {
                tracing::info!("audio interruption: {event:?}");
                if !event.reopens() {
                    continue;
                }
            }
            Err(RecvTimeoutError::Timeout) => continue,
        }
        // Stop the old stream first: a stuck one's thread spins on the error until it is dropped.
        drop(current.take());
        // Count the new stream's callbacks from zero, so the log says when it runs.
        callbacks.store(0, Ordering::Relaxed);
        pulse = Pulse::new(Instant::now());
        let mut failures = 0u32;
        loop {
            let wait = REOPEN_BACKOFF.saturating_sub(last_open.elapsed());
            match rx.recv_timeout(wait) {
                Ok(Msg::Stop) | Err(RecvTimeoutError::Disconnected) => return,
                // The device is being reopened already: wait out the rest of the backoff.
                Ok(Msg::Reopen | Msg::Interruption(_)) => continue,
                Err(RecvTimeoutError::Timeout) => {}
            }
            last_open = Instant::now();
            match open_device(&stream, &feeder, &callbacks, &gate, &tx) {
                Ok(opened) => {
                    gate.lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .reopened();
                    tracing::info!(
                        channels = opened.channels,
                        buffer_frames = ?opened.buffer_frames,
                        "audio output reopened"
                    );
                    current = Some(opened.stream);
                    break;
                }
                Err(e) => {
                    if failures == 0 {
                        tracing::warn!("audio output did not reopen: {e}; trying again");
                    } else {
                        tracing::debug!("audio output did not reopen: {e}");
                    }
                    failures += 1;
                }
            }
        }
    }
}

/// Opens the default output device for `stream` and starts it.
fn open_device(
    stream: &AudioStream,
    feeder: &Arc<Feeder>,
    callbacks: &Arc<AtomicU64>,
    gate: &Arc<Mutex<ErrorGate>>,
    tx: &Sender<Msg>,
) -> Result<Opened, AudioError> {
    // iOS: an output unit started without an active audio session can abort the app (B12).
    crate::session::prepare()?;
    let host = cpal::default_host();
    let device = host.default_output_device().ok_or(AudioError::NoDevice)?;
    let ranges: Vec<SupportedStreamConfigRange> = device
        .supported_output_configs()
        .map_err(|e| AudioError::Device(e.to_string()))?
        .collect();
    let want = stream.channels() as u16;
    let range = pick(&ranges, want).ok_or_else(|| {
        AudioError::Device("the output device cannot play 48 kHz float or 16-bit audio".into())
    })?;
    let period = DEVICE_PERIOD_PACKETS * stream.config().frame_samples;
    let buffer_frames = match range.buffer_size() {
        SupportedBufferSize::Range { min, max } => Some(period.clamp(*min, *max)),
        SupportedBufferSize::Unknown => None,
    };
    let config = StreamConfig {
        channels: range.channels(),
        sample_rate: SAMPLE_RATE,
        buffer_size: buffer_frames.map_or(cpal::BufferSize::Default, cpal::BufferSize::Fixed),
    };
    let src_ch = stream.channels();
    let out = match range.sample_format() {
        SampleFormat::F32 => build::<f32>(&device, &config, src_ch, feeder, callbacks, gate, tx)?,
        _ => build::<i16>(&device, &config, src_ch, feeder, callbacks, gate, tx)?,
    };
    out.play().map_err(|e| AudioError::Device(e.to_string()))?;
    tracing::info!(
        channels = config.channels,
        ?buffer_frames,
        "audio output started"
    );
    Ok(Opened {
        stream: out,
        channels: config.channels,
        buffer_frames,
    })
}

/// The best config: 48 kHz, f32 before i16, the stream's channel count before stereo.
fn pick(ranges: &[SupportedStreamConfigRange], want: u16) -> Option<&SupportedStreamConfigRange> {
    let rate_ok = |r: &&SupportedStreamConfigRange| {
        r.min_sample_rate() <= SAMPLE_RATE && SAMPLE_RATE <= r.max_sample_rate()
    };
    let score = |r: &SupportedStreamConfigRange| {
        let channels = if r.channels() == want {
            0
        } else if r.channels() == 2 {
            1
        } else {
            2
        };
        let format = match r.sample_format() {
            SampleFormat::F32 => 0,
            SampleFormat::I16 => 1,
            _ => 9,
        };
        (channels, format)
    };
    ranges
        .iter()
        .filter(rate_ok)
        .filter(|r| score(r).1 < 9)
        .min_by_key(|r| score(r))
}

fn kind(e: &StreamError) -> ErrorKind {
    match e {
        StreamError::BufferUnderrun => ErrorKind::Underrun,
        _ => ErrorKind::Other,
    }
}

fn build<T>(
    device: &cpal::Device,
    config: &StreamConfig,
    src_ch: usize,
    feeder: &Arc<Feeder>,
    callbacks: &Arc<AtomicU64>,
    gate: &Arc<Mutex<ErrorGate>>,
    tx: &Sender<Msg>,
) -> Result<cpal::Stream, AudioError>
where
    T: SizedSample + FromSample<f32>,
{
    let dst_ch = usize::from(config.channels);
    // Room for the largest callback, so the callback never allocates.
    let mut decoded: Vec<f32> = Vec::with_capacity(8192 * src_ch);
    let mut mixed: Vec<f32> = Vec::with_capacity(8192 * dst_ch);
    let feeder = feeder.clone();
    let callbacks = callbacks.clone();
    let gate = gate.clone();
    let tx = tx.clone();
    device
        .build_output_stream::<T, _, _>(
            config,
            move |out: &mut [T], _| {
                callbacks.fetch_add(1, Ordering::Relaxed);
                let frames = out.len() / dst_ch;
                decoded.resize(frames * src_ch, 0.0);
                feeder.read(&mut decoded);
                mixed.resize(out.len(), 0.0);
                remix(&decoded, src_ch, &mut mixed, dst_ch);
                for (o, &v) in out.iter_mut().zip(&mixed) {
                    *o = T::from_sample(v.clamp(-1.0, 1.0));
                }
            },
            move |e| {
                let action = gate
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .on_error(kind(&e), Instant::now());
                match action.log {
                    Some(0) => tracing::warn!("audio output error: {e}"),
                    Some(n) => tracing::warn!("audio output error: {e} ({n} more not shown)"),
                    None => {}
                }
                if action.reopen {
                    let _ = tx.send(Msg::Reopen);
                }
            },
            None,
        )
        .map_err(|e| AudioError::Device(e.to_string()))
}
