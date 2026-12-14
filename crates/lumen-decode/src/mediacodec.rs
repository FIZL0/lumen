//! MediaCodec backend for Android, through the NDK's `AMediaCodec` (the `ndk` crate), not JNI, so
//! the decode thread never attaches to the JVM.
//!
//! This is the byte-buffer path: the codec is configured with no output surface, and each decoded
//! picture is copied out of its output buffer into a [`CpuFrame`] (NV12, P010 or I420, whichever the
//! codec writes), which the wgpu uploader takes like any other CPU frame. Zero copy through
//! `AHardwareBuffer` is a later step (docs/mobile.md).
//!
//! The pure part (MIME types, reading the output format, copying planes) builds on every platform
//! for the unit tests; the codec itself only on Android.

use crate::{
    ChromaFormat, Codec, ColorSpace, CpuFrame, CpuLayout, CpuPlane, DecodeError, FrameFormat,
};

/// `MediaCodecInfo.CodecCapabilities.COLOR_FormatYUV420Planar`: I420.
pub const COLOR_FORMAT_YUV420_PLANAR: i32 = 19;
/// `COLOR_FormatYUV420SemiPlanar`: NV12.
pub const COLOR_FORMAT_YUV420_SEMI_PLANAR: i32 = 21;
/// `COLOR_FormatYUVP010`: P010 (API 29).
pub const COLOR_FORMAT_YUV_P010: i32 = 54;
/// `COLOR_FormatYUV420Flexible`: the codec picks; in byte-buffer mode it writes what was asked for.
pub const COLOR_FORMAT_YUV420_FLEXIBLE: i32 = 0x7F42_0888;
/// Qualcomm's NV12 (`QOMX_COLOR_FormatYUV420SemiPlanar`).
pub const COLOR_FORMAT_QCOM_SEMI_PLANAR: i32 = 0x7FA3_0C00;
/// Qualcomm's NV12 with padded rows and planes (`QOMX_COLOR_FORMATYUV420PackedSemiPlanar32m`);
/// the padding is in `stride` and `slice-height`.
pub const COLOR_FORMAT_QCOM_SEMI_PLANAR_32M: i32 = 0x7FA3_0C04;

/// The MediaCodec MIME type of a codec.
pub fn mime_type(codec: Codec) -> &'static str {
    match codec {
        Codec::H264 => "video/avc",
        Codec::Hevc => "video/hevc",
        Codec::Av1 => "video/av01",
    }
}

/// Names of Android's own software decoders for a codec, newest first (Codec2, then OMX).
pub fn software_decoder_names(codec: Codec) -> &'static [&'static str] {
    match codec {
        Codec::H264 => &["c2.android.avc.decoder", "OMX.google.h264.decoder"],
        Codec::Hevc => &["c2.android.hevc.decoder", "OMX.google.hevc.decoder"],
        Codec::Av1 => &["c2.android.av1.decoder", "c2.android.av1-dav1d.decoder"],
    }
}

/// True when a decoder of this name decodes in software.
pub fn is_software_decoder_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.starts_with("c2.android.")
        || lower.starts_with("omx.google.")
        || lower.contains(".sw.")
        || lower.ends_with(".sw")
        // The emulator's codecs: software in the host, whatever the name says.
        || lower.starts_with("c2.goldfish.")
        || lower.starts_with("omx.android.goldfish.")
}

/// The integer keys of an output `MediaFormat` that say how a picture is laid out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OutputFormatKeys {
    pub color_format: Option<i32>,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub stride: Option<i32>,
    pub slice_height: Option<i32>,
    pub crop_left: Option<i32>,
    pub crop_top: Option<i32>,
    pub crop_right: Option<i32>,
    pub crop_bottom: Option<i32>,
    /// `color-standard`: 1 BT.709, 2 and 4 BT.601, 6 BT.2020.
    pub color_standard: Option<i32>,
    /// `color-range`: 1 full, 2 limited.
    pub color_range: Option<i32>,
}

/// Where the planes of a decoded picture sit in an output buffer, and what part is visible.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutputLayout {
    pub layout: CpuLayout,
    pub format: FrameFormat,
    /// Bytes from one row of the luma plane to the next in the buffer.
    pub stride: usize,
    /// Rows of the luma plane in the buffer (the chroma starts after this many).
    pub slice_height: usize,
    /// Top-left corner of the visible picture, in luma samples.
    pub crop_left: usize,
    pub crop_top: usize,
}

impl OutputLayout {
    /// Reads the layout from the output format. `asked` is what to assume when the codec answers
    /// "flexible" (in byte-buffer mode that is the colour format given at configure).
    pub fn from_keys(keys: &OutputFormatKeys, asked: CpuLayout) -> Result<Self, DecodeError> {
        let color_format = keys.color_format.unwrap_or(COLOR_FORMAT_YUV420_FLEXIBLE);
        let layout = match color_format {
            COLOR_FORMAT_YUV420_PLANAR => CpuLayout::I420,
            COLOR_FORMAT_YUV420_SEMI_PLANAR
            | COLOR_FORMAT_QCOM_SEMI_PLANAR
            | COLOR_FORMAT_QCOM_SEMI_PLANAR_32M => CpuLayout::Nv12,
            COLOR_FORMAT_YUV_P010 => CpuLayout::P010,
            // The format keys do not give the bit depth, so a 10-bit stream answered with
            // "flexible" would be read as 8 bit; decoders that write P010 say 54 instead.
            COLOR_FORMAT_YUV420_FLEXIBLE => asked,
            other => {
                return Err(DecodeError::Unsupported(format!(
                    "MediaCodec output colour format {other:#x}"
                )))
            }
        };
        let positive = |v: Option<i32>| v.filter(|&v| v > 0).map(|v| v as usize);
        let width = positive(keys.width)
            .ok_or_else(|| DecodeError::Backend("MediaCodec output format has no width".into()))?;
        let height = positive(keys.height)
            .ok_or_else(|| DecodeError::Backend("MediaCodec output format has no height".into()))?;
        // The crop rectangle is inclusive on both ends; without one the whole picture shows.
        let crop = match (
            keys.crop_left,
            keys.crop_top,
            keys.crop_right,
            keys.crop_bottom,
        ) {
            (Some(l), Some(t), Some(r), Some(b)) if l >= 0 && t >= 0 && r >= l && b >= t => Some((
                l as usize,
                t as usize,
                (r - l + 1) as usize,
                (b - t + 1) as usize,
            )),
            _ => None,
        };
        let (crop_left, crop_top, vis_w, vis_h) = crop.unwrap_or((0, 0, width, height));
        let bps = layout.bytes_per_sample();
        let stride = positive(keys.stride)
            .unwrap_or(width * bps)
            .max(width * bps);
        let slice_height = positive(keys.slice_height).unwrap_or(height).max(height);
        if crop_left + vis_w > width || crop_top + vis_h > height {
            return Err(DecodeError::Backend(format!(
                "MediaCodec crop {vis_w}x{vis_h}+{crop_left}+{crop_top} outside {width}x{height}"
            )));
        }
        let color_space = match keys.color_standard {
            Some(1) => ColorSpace::Bt709,
            Some(2) | Some(4) => ColorSpace::Bt601,
            Some(6) => ColorSpace::Bt2020,
            _ => ColorSpace::Unspecified,
        };
        Ok(OutputLayout {
            layout,
            format: FrameFormat {
                width: vis_w as u32,
                height: vis_h as u32,
                chroma: ChromaFormat::Yuv420,
                bit_depth: if layout == CpuLayout::P010 { 10 } else { 8 },
                color_space,
                full_range: keys.color_range == Some(1),
            },
            stride,
            slice_height,
            // 4:2:0 chroma cannot start on an odd sample; round down as decoders do.
            crop_left: crop_left & !1,
            crop_top: crop_top & !1,
        })
    }

    /// Copies the visible picture out of one output buffer (the bytes MediaCodec says hold the
    /// picture, from the buffer info's offset) into tightly packed planes.
    pub fn copy_frame(&self, data: &[u8], pts: Option<i64>) -> Result<CpuFrame, DecodeError> {
        let bps = self.layout.bytes_per_sample();
        let w = self.format.width as usize;
        let h = self.format.height as usize;
        let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
        let luma_size = self.stride * self.slice_height;
        let mut planes = Vec::with_capacity(3);
        // (start of the plane in the buffer, its row stride, samples per row, rows,
        //  samples per stored element, first column, first row)
        let mut specs = vec![(0, self.stride, w, h, 1, self.crop_left, self.crop_top)];
        if self.layout.is_semi_planar() {
            specs.push((
                luma_size,
                self.stride,
                cw,
                ch,
                2,
                self.crop_left / 2,
                self.crop_top / 2,
            ));
        } else {
            let cstride = self.stride / 2;
            let csize = cstride * self.slice_height.div_ceil(2);
            for i in 0..2 {
                specs.push((
                    luma_size + i * csize,
                    cstride,
                    cw,
                    ch,
                    1,
                    self.crop_left / 2,
                    self.crop_top / 2,
                ));
            }
        }
        for (start, stride, pw, ph, per, x0, y0) in specs {
            let row_bytes = pw * per * bps;
            let mut out = Vec::with_capacity(row_bytes * ph);
            for row in 0..ph {
                let from = start + (y0 + row) * stride + x0 * per * bps;
                let src = data.get(from..from + row_bytes).ok_or_else(|| {
                    DecodeError::Backend(format!(
                        "MediaCodec output buffer of {} bytes too short for {:?} {w}x{h} \
                         (stride {}, slice height {})",
                        data.len(),
                        self.layout,
                        self.stride,
                        self.slice_height
                    ))
                })?;
                out.extend_from_slice(src);
            }
            planes.push(CpuPlane {
                data: out,
                stride: row_bytes,
                width: pw as u32,
                height: ph as u32,
            });
        }
        Ok(CpuFrame {
            format: self.format,
            layout: self.layout,
            planes,
            pts,
        })
    }
}

#[cfg(target_os = "android")]
pub use imp::MediaCodecDecoder;

#[cfg(target_os = "android")]
mod imp {
    use std::collections::VecDeque;
    use std::time::Duration;

    use ndk::media::media_codec::{
        DequeuedInputBufferResult, DequeuedOutputBufferInfoResult, MediaCodec, MediaCodecDirection,
    };
    use ndk::media::media_format::MediaFormat;

    use super::*;
    use crate::{Acceleration, DecodedFrame, DecoderConfig, EncodedFrame, VideoDecoder};

    /// `BUFFER_FLAG_END_OF_STREAM`.
    const FLAG_END_OF_STREAM: u32 = 4;
    /// How long `send` waits for a free input buffer before answering `Full`.
    const INPUT_TIMEOUT: Duration = Duration::from_millis(5);
    /// How long the first `receive` after a `send` waits for the picture; later calls do not
    /// wait. A low-latency hardware decoder answers well inside this.
    const OUTPUT_TIMEOUT: Duration = Duration::from_millis(10);
    /// How long `receive` waits for each picture while draining after `flush`. Draining is only
    /// done at the end of a stream, so it may be slow: the emulator's decoder, freshly reset,
    /// took over 100 ms.
    const DRAIN_TIMEOUT: Duration = Duration::from_secs(1);
    /// The size the codec is opened at; the stream's own size arrives with the first output
    /// format change, and byte-buffer output follows it.
    const OPEN_WIDTH: i32 = 1920;
    const OPEN_HEIGHT: i32 = 1080;
    /// Vendor keys that turn on a decoder's low-latency mode. Unknown keys are normally ignored,
    /// but some decoders refuse to configure with them, so opening retries without.
    const VENDOR_LOW_LATENCY_KEYS: &[&str] = &[
        "vendor.qti-ext-dec-low-latency.enable",
        "vendor.hisi-ext-low-latency-video-dec.video-scene-for-low-latency-req",
        "vendor.rtc-ext-dec-low-latency.enable",
        "vendor.low-latency.enable",
    ];

    /// Decodes through an `AMediaCodec` into CPU frames.
    pub struct MediaCodecDecoder {
        codec: MediaCodec,
        hardware: bool,
        layout: Option<OutputLayout>,
        /// Access units queued and not yet come out.
        pending: usize,
        /// True until the first `receive` after a `send` has waited for its picture.
        wait_next: bool,
        draining: bool,
        /// Pictures read while answering `Full`-free paths, kept for `receive`.
        ready: VecDeque<CpuFrame>,
    }

    // SAFETY: an `AMediaCodec` may be used from any thread as long as calls do not overlap,
    // which `&mut self` on every call that touches it guarantees.
    unsafe impl Send for MediaCodecDecoder {}

    fn backend_err(what: &str, e: impl std::fmt::Display) -> DecodeError {
        DecodeError::Backend(format!("MediaCodec {what}: {e}"))
    }

    fn input_format(codec: Codec, vendor_keys: bool) -> MediaFormat {
        let mut f = MediaFormat::new();
        f.set_str("mime", mime_type(codec));
        f.set_i32("width", OPEN_WIDTH);
        f.set_i32("height", OPEN_HEIGHT);
        // Ask for NV12, which every byte-buffer decoder can write and the uploader takes.
        f.set_i32("color-format", COLOR_FORMAT_YUV420_SEMI_PLANAR);
        // KEY_LOW_LATENCY (API 30, ignored below) and KEY_PRIORITY 0 (real time).
        f.set_i32("low-latency", 1);
        f.set_i32("priority", 0);
        if vendor_keys {
            for key in VENDOR_LOW_LATENCY_KEYS {
                f.set_i32(key, 1);
            }
        }
        f
    }

    fn create(config: &DecoderConfig) -> Result<MediaCodec, DecodeError> {
        let mime = mime_type(config.codec);
        let codec = if config.acceleration == Acceleration::Software {
            software_decoder_names(config.codec)
                .iter()
                .find_map(|name| MediaCodec::from_codec_name(name))
        } else {
            MediaCodec::from_decoder_type(mime)
        };
        codec.ok_or_else(|| DecodeError::Unsupported(format!("no MediaCodec decoder for {mime}")))
    }

    fn keys(f: &MediaFormat) -> OutputFormatKeys {
        OutputFormatKeys {
            color_format: f.i32("color-format"),
            width: f.i32("width"),
            height: f.i32("height"),
            stride: f.i32("stride"),
            slice_height: f.i32("slice-height"),
            crop_left: f.i32("crop-left"),
            crop_top: f.i32("crop-top"),
            crop_right: f.i32("crop-right"),
            crop_bottom: f.i32("crop-bottom"),
            color_standard: f.i32("color-standard"),
            color_range: f.i32("color-range"),
        }
    }

    impl MediaCodecDecoder {
        pub fn open(config: DecoderConfig) -> Result<Self, DecodeError> {
            let mut codec = create(&config)?;
            if let Err(e) = codec.configure(
                &input_format(config.codec, true),
                None,
                MediaCodecDirection::Decoder,
            ) {
                tracing::debug!("MediaCodec refused the vendor low-latency keys ({e}); retrying");
                // A failed configure leaves the codec unusable; start from a new one.
                drop(codec);
                codec = create(&config)?;
                codec
                    .configure(
                        &input_format(config.codec, false),
                        None,
                        MediaCodecDirection::Decoder,
                    )
                    .map_err(|e| backend_err("configure", e))?;
            }
            codec.start().map_err(|e| backend_err("start", e))?;
            let (name, hardware) = match codec.name() {
                Ok(name) => {
                    let hw = !is_software_decoder_name(&name);
                    (name, hw)
                }
                // No name to go by: a decoder opened by name is software, the platform's
                // pick for a MIME type is usually hardware.
                Err(e) => {
                    tracing::debug!("MediaCodec name: {e}");
                    let hw = config.acceleration != Acceleration::Software;
                    ("an unnamed MediaCodec decoder".to_owned(), hw)
                }
            };
            if config.acceleration == Acceleration::Hardware && !hardware {
                return Err(DecodeError::Unsupported(format!(
                    "{name} is a software decoder and hardware was asked for"
                )));
            }
            tracing::info!("MediaCodec decoder {name} (hardware: {hardware})");
            Ok(MediaCodecDecoder {
                codec,
                hardware,
                layout: None,
                pending: 0,
                wait_next: false,
                draining: false,
                ready: VecDeque::new(),
            })
        }

        fn read_layout(&mut self) -> Result<(), DecodeError> {
            let f = self.codec.output_format();
            let layout = OutputLayout::from_keys(&keys(&f), CpuLayout::Nv12)?;
            tracing::debug!("MediaCodec output format: {layout:?}");
            self.layout = Some(layout);
            Ok(())
        }

        /// One step of the output side: a picture, `None` when none came in `timeout`.
        fn dequeue(&mut self, timeout: Duration) -> Result<Option<CpuFrame>, DecodeError> {
            loop {
                let result = self
                    .codec
                    .dequeue_output_buffer(timeout)
                    .map_err(|e| backend_err("dequeue output", e))?;
                match result {
                    // After `flush`, `None` means drained, so running out of time is an error.
                    DequeuedOutputBufferInfoResult::TryAgainLater if self.draining => {
                        self.draining = false;
                        return Err(DecodeError::Backend(
                            "MediaCodec did not finish draining in time".into(),
                        ));
                    }
                    DequeuedOutputBufferInfoResult::TryAgainLater => return Ok(None),
                    DequeuedOutputBufferInfoResult::OutputFormatChanged => {
                        self.read_layout()?;
                    }
                    DequeuedOutputBufferInfoResult::OutputBuffersChanged => {}
                    DequeuedOutputBufferInfoResult::Buffer(buffer) => {
                        let info = *buffer.info();
                        let eos = info.flags() & FLAG_END_OF_STREAM != 0;
                        let size = info.size().max(0) as usize;
                        // Every error below is held until the buffer is given back.
                        let frame = if size == 0 {
                            None
                        } else {
                            let layout = match self.layout {
                                Some(l) => Ok(l),
                                // Some codecs never announce the format before the first buffer.
                                None => OutputLayout::from_keys(
                                    &keys(&self.codec.output_format()),
                                    CpuLayout::Nv12,
                                ),
                            };
                            let offset = info.offset().max(0) as usize;
                            let data = buffer.buffer();
                            Some(layout.and_then(|layout| {
                                self.layout = Some(layout);
                                let bytes = data.get(offset..offset + size).ok_or_else(|| {
                                    DecodeError::Backend(format!(
                                        "MediaCodec output range {offset}+{size} outside its \
                                         {}-byte buffer",
                                        data.len()
                                    ))
                                })?;
                                layout.copy_frame(bytes, Some(info.presentation_time_us()))
                            }))
                        };
                        self.codec
                            .release_output_buffer(buffer, false)
                            .map_err(|e| backend_err("release output", e))?;
                        self.pending = self.pending.saturating_sub(1);
                        if eos {
                            self.draining = false;
                            self.pending = 0;
                        }
                        match frame {
                            Some(f) => return f.map(Some),
                            None if eos => return Ok(None),
                            None => continue,
                        }
                    }
                }
            }
        }
    }

    impl VideoDecoder for MediaCodecDecoder {
        fn backend(&self) -> &'static str {
            "mediacodec"
        }

        fn is_hardware(&self) -> bool {
            self.hardware
        }

        fn send(&mut self, frame: &EncodedFrame<'_>) -> Result<(), DecodeError> {
            let result = self
                .codec
                .dequeue_input_buffer(INPUT_TIMEOUT)
                .map_err(|e| backend_err("dequeue input", e))?;
            let mut buffer = match result {
                DequeuedInputBufferResult::Buffer(b) => b,
                DequeuedInputBufferResult::TryAgainLater => {
                    // Take one picture out now, so the next `send` finds a buffer.
                    if let Some(f) = self.dequeue(Duration::ZERO)? {
                        self.ready.push_back(f);
                    }
                    return Err(DecodeError::Full);
                }
            };
            let capacity = buffer.buffer_mut().len();
            if capacity < frame.data.len() {
                // Hand the empty buffer back so it is not lost.
                let _ = self.codec.queue_input_buffer(buffer, 0, 0, 0, 0);
                return Err(DecodeError::Backend(format!(
                    "access unit of {} bytes does not fit MediaCodec's {capacity}-byte input buffer",
                    frame.data.len(),
                )));
            }
            for (d, s) in buffer.buffer_mut().iter_mut().zip(frame.data) {
                d.write(*s);
            }
            // The Annex B access unit goes in as it is: start codes and in-band parameter
            // sets are what MediaCodec expects. The timestamp round-trips through u64.
            self.codec
                .queue_input_buffer(buffer, 0, frame.data.len(), frame.pts as u64, 0)
                .map_err(|e| backend_err("queue input", e))?;
            self.pending += 1;
            self.wait_next = true;
            Ok(())
        }

        fn receive(&mut self) -> Result<Option<DecodedFrame>, DecodeError> {
            if let Some(f) = self.ready.pop_front() {
                return Ok(Some(DecodedFrame::Cpu(f)));
            }
            let timeout = if self.draining {
                DRAIN_TIMEOUT
            } else if self.wait_next && self.pending > 0 {
                OUTPUT_TIMEOUT
            } else {
                Duration::ZERO
            };
            self.wait_next = false;
            Ok(self.dequeue(timeout)?.map(DecodedFrame::Cpu))
        }

        fn flush(&mut self) -> Result<(), DecodeError> {
            let deadline = std::time::Instant::now() + DRAIN_TIMEOUT;
            loop {
                match self
                    .codec
                    .dequeue_input_buffer(INPUT_TIMEOUT)
                    .map_err(|e| backend_err("dequeue input", e))?
                {
                    DequeuedInputBufferResult::Buffer(b) => {
                        self.codec
                            .queue_input_buffer(b, 0, 0, 0, FLAG_END_OF_STREAM)
                            .map_err(|e| backend_err("queue end of stream", e))?;
                        self.draining = true;
                        return Ok(());
                    }
                    DequeuedInputBufferResult::TryAgainLater => {
                        if let Some(f) = self.dequeue(Duration::ZERO)? {
                            self.ready.push_back(f);
                        }
                        if std::time::Instant::now() > deadline {
                            return Err(DecodeError::Backend(
                                "MediaCodec has no input buffer for end of stream".into(),
                            ));
                        }
                    }
                }
            }
        }

        fn reset(&mut self) {
            if let Err(e) = self.codec.flush() {
                tracing::debug!("MediaCodec flush: {e}");
            }
            self.pending = 0;
            self.wait_next = false;
            self.draining = false;
            self.ready.clear();
        }
    }

    impl Drop for MediaCodecDecoder {
        fn drop(&mut self) {
            let _ = self.codec.stop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(color_format: i32, w: i32, h: i32, stride: i32, slice: i32) -> OutputFormatKeys {
        OutputFormatKeys {
            color_format: Some(color_format),
            width: Some(w),
            height: Some(h),
            stride: Some(stride),
            slice_height: Some(slice),
            ..Default::default()
        }
    }

    #[test]
    fn mime_types() {
        assert_eq!(mime_type(Codec::H264), "video/avc");
        assert_eq!(mime_type(Codec::Hevc), "video/hevc");
        assert_eq!(mime_type(Codec::Av1), "video/av01");
    }

    #[test]
    fn software_names() {
        assert!(is_software_decoder_name("c2.android.avc.decoder"));
        assert!(is_software_decoder_name("OMX.google.h264.decoder"));
        assert!(is_software_decoder_name("c2.goldfish.h264.decoder"));
        assert!(!is_software_decoder_name("c2.qti.avc.decoder"));
        assert!(!is_software_decoder_name("c2.exynos.hevc.decoder"));
        assert!(!is_software_decoder_name("OMX.MTK.VIDEO.DECODER.AVC"));
    }

    #[test]
    fn colour_formats_map_to_layouts() {
        let l = |cf| OutputLayout::from_keys(&keys(cf, 4, 4, 4, 4), CpuLayout::Nv12).unwrap();
        assert_eq!(l(COLOR_FORMAT_YUV420_PLANAR).layout, CpuLayout::I420);
        assert_eq!(l(COLOR_FORMAT_YUV420_SEMI_PLANAR).layout, CpuLayout::Nv12);
        assert_eq!(l(COLOR_FORMAT_QCOM_SEMI_PLANAR_32M).layout, CpuLayout::Nv12);
        assert_eq!(l(COLOR_FORMAT_YUV420_FLEXIBLE).layout, CpuLayout::Nv12);
        let p010 =
            OutputLayout::from_keys(&keys(COLOR_FORMAT_YUV_P010, 4, 4, 8, 4), CpuLayout::Nv12)
                .unwrap();
        assert_eq!(p010.layout, CpuLayout::P010);
        assert_eq!(p010.format.bit_depth, 10);
        assert!(OutputLayout::from_keys(&keys(0x7f00_0789, 4, 4, 4, 4), CpuLayout::Nv12).is_err());
    }

    #[test]
    fn missing_stride_falls_back_to_width() {
        let k = OutputFormatKeys {
            color_format: Some(COLOR_FORMAT_YUV_P010),
            width: Some(6),
            height: Some(2),
            stride: Some(0),
            ..Default::default()
        };
        let l = OutputLayout::from_keys(&k, CpuLayout::Nv12).unwrap();
        assert_eq!(l.stride, 12);
        assert_eq!(l.slice_height, 2);
        assert!(OutputLayout::from_keys(&OutputFormatKeys::default(), CpuLayout::Nv12).is_err());
    }

    #[test]
    fn colour_keys() {
        let mut k = keys(COLOR_FORMAT_YUV420_SEMI_PLANAR, 2, 2, 2, 2);
        k.color_standard = Some(1);
        k.color_range = Some(1);
        let l = OutputLayout::from_keys(&k, CpuLayout::Nv12).unwrap();
        assert_eq!(l.format.color_space, ColorSpace::Bt709);
        assert!(l.format.full_range);
        k.color_standard = Some(4);
        k.color_range = Some(2);
        let l = OutputLayout::from_keys(&k, CpuLayout::Nv12).unwrap();
        assert_eq!(l.format.color_space, ColorSpace::Bt601);
        assert!(!l.format.full_range);
    }

    /// A 4x2 NV12 picture in a buffer with stride 8 and slice height 4 (padded like Qualcomm's).
    #[test]
    fn nv12_with_padding_is_copied_tight() {
        let l = OutputLayout::from_keys(
            &keys(COLOR_FORMAT_QCOM_SEMI_PLANAR_32M, 4, 2, 8, 4),
            CpuLayout::Nv12,
        )
        .unwrap();
        let mut buf = vec![0xEEu8; 8 * 4 + 8 * 2];
        buf[0..4].copy_from_slice(&[1, 2, 3, 4]);
        buf[8..12].copy_from_slice(&[5, 6, 7, 8]);
        buf[32..36].copy_from_slice(&[10, 20, 11, 21]);
        let f = l.copy_frame(&buf, Some(7)).unwrap();
        assert_eq!(f.layout, CpuLayout::Nv12);
        assert_eq!(f.planes[0].data, vec![1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(f.planes[0].stride, 4);
        assert_eq!(f.planes[1].data, vec![10, 20, 11, 21]);
        assert_eq!((f.planes[1].width, f.planes[1].height), (2, 1));
        assert_eq!(f.sample(0, 3, 1), 8);
        assert_eq!(f.sample(1, 1, 0), 11);
        assert_eq!(f.sample(2, 1, 0), 21);
        assert_eq!(f.pts, Some(7));
    }

    #[test]
    fn i420_planes_follow_the_slice_height() {
        // 4x2 luma with stride 4 and slice height 4; chroma planes stride 2, 2 rows each.
        let l = OutputLayout::from_keys(
            &keys(COLOR_FORMAT_YUV420_PLANAR, 4, 2, 4, 4),
            CpuLayout::Nv12,
        )
        .unwrap();
        let mut buf = vec![0u8; 16 + 4 + 4];
        buf[16..18].copy_from_slice(&[30, 31]);
        buf[20..22].copy_from_slice(&[40, 41]);
        let f = l.copy_frame(&buf, None).unwrap();
        assert_eq!(f.planes.len(), 3);
        assert_eq!(f.planes[1].data, vec![30, 31]);
        assert_eq!(f.planes[2].data, vec![40, 41]);
        assert_eq!(f.sample(2, 1, 0), 41);
    }

    #[test]
    fn p010_keeps_its_high_bits() {
        let l = OutputLayout::from_keys(&keys(COLOR_FORMAT_YUV_P010, 2, 2, 4, 2), CpuLayout::Nv12)
            .unwrap();
        let mut buf = Vec::new();
        for v in [100u16, 200, 300, 400, 512, 640] {
            buf.extend_from_slice(&(v << 6).to_le_bytes());
        }
        let f = l.copy_frame(&buf, None).unwrap();
        assert_eq!(f.sample(0, 1, 1), 400);
        assert_eq!(f.sample(1, 0, 0), 512);
        assert_eq!(f.sample(2, 0, 0), 640);
    }

    #[test]
    fn crop_selects_the_visible_part() {
        // 1088 rows coded, 1080 shown is the usual case; here 4x4 coded, 2x2 shown at (2, 2).
        let mut k = keys(COLOR_FORMAT_YUV420_SEMI_PLANAR, 4, 4, 4, 4);
        k.crop_left = Some(2);
        k.crop_top = Some(2);
        k.crop_right = Some(3);
        k.crop_bottom = Some(3);
        let l = OutputLayout::from_keys(&k, CpuLayout::Nv12).unwrap();
        assert_eq!((l.format.width, l.format.height), (2, 2));
        let mut buf: Vec<u8> = (0..16).collect();
        buf.extend_from_slice(&[0, 0, 0, 0, 0, 0, 90, 91]);
        let f = l.copy_frame(&buf, None).unwrap();
        assert_eq!(f.planes[0].data, vec![10, 11, 14, 15]);
        assert_eq!(f.planes[1].data, vec![90, 91]);
    }

    #[test]
    fn short_buffer_is_an_error() {
        let l = OutputLayout::from_keys(
            &keys(COLOR_FORMAT_YUV420_SEMI_PLANAR, 4, 4, 4, 4),
            CpuLayout::Nv12,
        )
        .unwrap();
        assert!(matches!(
            l.copy_frame(&[0; 10], None),
            Err(DecodeError::Backend(_))
        ));
    }
}
