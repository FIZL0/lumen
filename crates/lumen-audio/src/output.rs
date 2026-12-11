//! Playback through the system's default output device (cpal).

use std::sync::Arc;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{
    FromSample, SampleFormat, SizedSample, StreamConfig, SupportedBufferSize,
    SupportedStreamConfigRange,
};

use crate::mix::remix;
use crate::ring::Feeder;
use crate::{AudioError, AudioStream, SAMPLE_RATE};

/// A running output stream; audio plays until it is dropped.
pub struct AudioOutput {
    _stream: cpal::Stream,
    channels: u16,
    buffer_frames: Option<u32>,
}

impl AudioOutput {
    /// Opens the default output device and plays `stream` through it. The device runs at 48 kHz
    /// with the stream's channel count when it can, stereo otherwise (surround is downmixed), and
    /// with a device buffer of one packet when the device allows it.
    pub fn open(stream: Arc<AudioStream>) -> Result<Self, AudioError> {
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
        let frame = stream.config().frame_samples;
        let buffer_frames = match range.buffer_size() {
            SupportedBufferSize::Range { min, max } => Some(frame.clamp(*min, *max)),
            SupportedBufferSize::Unknown => None,
        };
        let config = StreamConfig {
            channels: range.channels(),
            sample_rate: SAMPLE_RATE,
            buffer_size: buffer_frames.map_or(cpal::BufferSize::Default, cpal::BufferSize::Fixed),
        };
        let out = match range.sample_format() {
            SampleFormat::F32 => build::<f32>(&device, &config, stream)?,
            _ => build::<i16>(&device, &config, stream)?,
        };
        out.play().map_err(|e| AudioError::Device(e.to_string()))?;
        tracing::info!(
            channels = config.channels,
            ?buffer_frames,
            "audio output started"
        );
        Ok(AudioOutput {
            _stream: out,
            channels: config.channels,
            buffer_frames,
        })
    }

    /// Channels the device plays.
    pub fn channels(&self) -> u16 {
        self.channels
    }

    /// Device buffer in frames, when a fixed size could be set.
    pub fn buffer_frames(&self) -> Option<u32> {
        self.buffer_frames
    }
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

fn build<T>(
    device: &cpal::Device,
    config: &StreamConfig,
    stream: Arc<AudioStream>,
) -> Result<cpal::Stream, AudioError>
where
    T: SizedSample + FromSample<f32>,
{
    let src_ch = stream.channels();
    let dst_ch = usize::from(config.channels);
    // Room for the largest callback, so the callback never allocates.
    let mut decoded: Vec<f32> = Vec::with_capacity(8192 * src_ch);
    let mut mixed: Vec<f32> = Vec::with_capacity(8192 * dst_ch);
    let feeder = Feeder::start(stream);
    device
        .build_output_stream::<T, _, _>(
            config,
            move |out: &mut [T], _| {
                let frames = out.len() / dst_ch;
                decoded.resize(frames * src_ch, 0.0);
                feeder.read(&mut decoded);
                mixed.resize(out.len(), 0.0);
                remix(&decoded, src_ch, &mut mixed, dst_ch);
                for (o, &v) in out.iter_mut().zip(&mixed) {
                    *o = T::from_sample(v.clamp(-1.0, 1.0));
                }
            },
            |e| tracing::warn!("audio output error: {e}"),
            None,
        )
        .map_err(|e| AudioError::Device(e.to_string()))
}
