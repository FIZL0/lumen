//! VideoToolbox backend for macOS and iOS: a `VTDecompressionSession` that decodes H.264, HEVC
//! and AV1 into `CVPixelBuffer`s (NV12, or P010 for 10-bit HEVC and AV1; for 4:4:4 HEVC the same two
//! planes with full-size chroma).
//!
//! The session needs the parameter sets, so [`VideoToolboxDecoder::open`] only checks the codec;
//! the session is made on the first access unit that carries them, and made again when they
//! change (a new resolution). Access units before that are dropped. Each access unit is rewritten
//! from Annex B to length-prefixed NAL units ([`crate::avcc`]), wrapped in a `CMSampleBuffer` and
//! decoded synchronously, so its picture is ready for [`VideoDecoder::receive`] as soon as
//! [`VideoDecoder::send`] returns. Pictures come out as [`DecodedFrame::Gpu`] holding the
//! `CVPixelBuffer`; [`HardwareFrame::download`] copies its planes to CPU memory (4:4:4 as three planes).
//!
//! AV1 is decoded only where `VTIsHardwareDecodeSupported` says the hardware has it (A17 Pro, M3
//! and later); elsewhere it returns `Unsupported`. Its "parameter set" is the sequence header OBU
//! of a key frame: the format description is made from the `av1C` record built from it
//! ([`crate::av1c`]), and temporal units go to the decoder as they came, with no rewrite.

use std::borrow::Cow;
use std::collections::VecDeque;
use std::ffi::{c_int, c_void};
use std::ptr::{self, NonNull};
use std::sync::{Arc, Mutex};

use objc2_core_foundation::{
    CFBoolean, CFData, CFDictionary, CFNumber, CFRetained, CFString, CFType,
};
use objc2_core_media::{
    CMBlockBuffer, CMFormatDescription, CMSampleBuffer, CMSampleTimingInfo, CMTime, CMTimeFlags,
    CMVideoCodecType, CMVideoFormatDescriptionCreate,
    CMVideoFormatDescriptionCreateFromH264ParameterSets,
    CMVideoFormatDescriptionCreateFromHEVCParameterSets, kCMBlockBufferAssureMemoryNowFlag,
    kCMFormatDescriptionExtension_BitsPerComponent, kCMFormatDescriptionExtension_FullRangeVideo,
    kCMFormatDescriptionExtension_SampleDescriptionExtensionAtoms,
    kCMFormatDescriptionExtension_YCbCrMatrix, kCMFormatDescriptionYCbCrMatrix_ITU_R_601_4,
    kCMFormatDescriptionYCbCrMatrix_ITU_R_709_2, kCMFormatDescriptionYCbCrMatrix_ITU_R_2020,
    kCMVideoCodecType_AV1, kCMVideoCodecType_H264, kCMVideoCodecType_HEVC,
};
use objc2_core_video::{
    CVImageBuffer, CVPixelBuffer, CVPixelBufferGetBaseAddressOfPlane,
    CVPixelBufferGetBytesPerRowOfPlane, CVPixelBufferGetHeight, CVPixelBufferGetHeightOfPlane,
    CVPixelBufferGetPixelFormatType, CVPixelBufferGetPlaneCount, CVPixelBufferGetWidth,
    CVPixelBufferGetWidthOfPlane, CVPixelBufferLockBaseAddress, CVPixelBufferLockFlags,
    CVPixelBufferUnlockBaseAddress, kCVImageBufferYCbCrMatrix_ITU_R_601_4,
    kCVImageBufferYCbCrMatrix_ITU_R_709_2, kCVImageBufferYCbCrMatrix_ITU_R_2020,
    kCVImageBufferYCbCrMatrixKey, kCVPixelBufferMetalCompatibilityKey,
    kCVPixelBufferPixelFormatTypeKey, kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange,
    kCVPixelFormatType_420YpCbCr10BiPlanarVideoRange,
    kCVPixelFormatType_444YpCbCr8BiPlanarVideoRange,
    kCVPixelFormatType_444YpCbCr10BiPlanarVideoRange, kCVReturnSuccess,
};
use objc2_video_toolbox::{
    VTDecodeFrameFlags, VTDecodeInfoFlags, VTDecompressionOutputCallbackRecord,
    VTDecompressionSession, VTIsHardwareDecodeSupported,
};

use crate::annexb::parameter_sets;
use crate::av1c::Av1Config;
use crate::avcc::{NAL_LENGTH_SIZE, hevc_is_10_bit, length_prefixed, pack_rows};
use crate::hevc_sps::HevcSampleFormat;
use crate::semi_planar::{PlaneView, luma_10_to_low_bits, split_cbcr_8, split_cbcr_10};
use crate::{
    Acceleration, ChromaFormat, Codec, ColorSpace, CpuFrame, CpuLayout, CpuPlane, DecodeError,
    DecodedFrame, DecoderConfig, EncodedFrame, FrameFormat, GpuFrame, HardwareFrame, RawSurface,
    SurfaceKind, VideoDecoder,
};

/// Decoded pictures waiting for `receive`; `send` answers `Full` at this many. The bound is
/// kept by `send`, not the output callback (which must not block or drop a picture), so the queue
/// can briefly hold more when a replaced session drains into it.
const QUEUE_LIMIT: usize = 4;

/// Timescale of the `CMTime` that carries an [`EncodedFrame::pts`] through the decoder. Any
/// value works: the pts goes in as the time's value and comes back out unchanged.
const PTS_TIMESCALE: i32 = 1000;

/// Decodes through VideoToolbox into `CVPixelBuffer`s.
pub struct VideoToolboxDecoder {
    config: DecoderConfig,
    // Dropped before `shared`: its `Drop` waits for and invalidates the session, so no output
    // callback can run once `shared` goes.
    session: Option<Session>,
    shared: Arc<Shared>,
    flushed: bool,
}

/// What the output callback hands to `receive`.
#[derive(Default)]
struct Shared {
    queue: Mutex<VecDeque<Result<Decoded, String>>>,
}

struct Decoded {
    buffer: PixelBuffer,
    pts: i64,
}

/// A retained `CVPixelBuffer`. Core Foundation reference counting is thread-safe, and the
/// buffer is only read (under a read-only lock) after the decoder has written it.
struct PixelBuffer(CFRetained<CVPixelBuffer>);

// SAFETY: see `PixelBuffer`: CF objects may be retained, released and read from any thread.
unsafe impl Send for PixelBuffer {}
unsafe impl Sync for PixelBuffer {}

/// A live decompression session and what it was made from.
struct Session {
    session: CFRetained<VTDecompressionSession>,
    format: CFRetained<CMFormatDescription>,
    /// The parameter sets (VPS, SPS, PPS; for AV1 the sequence header OBU) the format
    /// description was made from, to spot a change.
    params: Vec<Vec<u8>>,
}

// SAFETY: a VTDecompressionSession may be used from any thread, one call at a time; the decoder
// is `Send` but not shared, so calls never overlap.
unsafe impl Send for Session {}

impl Drop for Session {
    fn drop(&mut self) {
        // SAFETY: the session is valid until invalidated, which happens only here.
        unsafe {
            self.session.wait_for_asynchronous_frames();
            self.session.invalidate();
        }
    }
}

fn codec_type(codec: Codec) -> CMVideoCodecType {
    match codec {
        Codec::H264 => kCMVideoCodecType_H264,
        Codec::Hevc => kCMVideoCodecType_HEVC,
        Codec::Av1 => kCMVideoCodecType_AV1,
    }
}

fn status_error(what: &str, status: i32) -> DecodeError {
    DecodeError::Backend(format!("{what} failed: OSStatus {status}"))
}

impl VideoToolboxDecoder {
    /// Checks that VideoToolbox can decode `config.codec`. No session is made yet (see the module
    /// docs). Software-only decoding is not offered here; [`crate::open`] goes to FFmpeg for it
    /// on macOS.
    pub fn open(config: DecoderConfig) -> Result<Self, DecodeError> {
        if config.acceleration == Acceleration::Software {
            return Err(DecodeError::Unsupported(
                "VideoToolbox is the hardware decoder; software decoding was asked for".into(),
            ));
        }
        // SAFETY: a plain query with a valid codec type.
        let hardware = unsafe { VTIsHardwareDecodeSupported(codec_type(config.codec)) };
        // iOS has no other decoder, so it tries VideoToolbox's own software path too for H.264
        // and HEVC. VideoToolbox has no software AV1 decoder, so AV1 needs the hardware.
        let software_ok = cfg!(target_os = "ios") && config.codec != Codec::Av1;
        if !hardware && !software_ok {
            return Err(DecodeError::Unsupported(format!(
                "no VideoToolbox hardware decoder for {:?}",
                config.codec
            )));
        }
        Ok(VideoToolboxDecoder {
            config,
            session: None,
            shared: Arc::default(),
            flushed: false,
        })
    }

    /// Makes the session for the parameter sets in `access_unit` if there is none yet or they
    /// changed. Returns false when there is no session and the unit cannot start one.
    fn ensure_session(&mut self, access_unit: &[u8]) -> Result<bool, DecodeError> {
        let codec = self.config.codec;
        if codec == Codec::Av1 {
            return self.ensure_av1_session(access_unit);
        }
        let sets = parameter_sets(codec, access_unit);
        if !sets.is_complete(codec) {
            return Ok(self.session.is_some());
        }
        let ordered = sets.ordered();
        if let Some(s) = &self.session {
            if s.params
                .iter()
                .map(Vec::as_slice)
                .eq(ordered.iter().copied())
            {
                return Ok(true);
            }
            tracing::debug!("VideoToolbox: parameter sets changed, new session");
        }
        // Drop the old session first: it drains its pictures into the queue before going.
        self.session = None;
        // VideoToolbox converts to the pixel format it is asked for, so ask for what the stream holds.
        let sps = sets.sps.first().filter(|_| codec == Codec::Hevc);
        let sample = sps.and_then(|s| HevcSampleFormat::parse(s));
        let output = OutputFormat {
            chroma: if sample.is_some_and(HevcSampleFormat::is_444) {
                ChromaFormat::Yuv444
            } else {
                ChromaFormat::Yuv420
            },
            // The Range Extensions profile that carries 4:4:4 does not name a depth, unlike Main 10.
            ten_bit: sps.is_some_and(|s| hevc_is_10_bit(s))
                || sample.is_some_and(|s| s.bit_depth > 8),
        };
        let format = h26x_format(codec, &ordered)?;
        self.session = Some(create_session(
            codec,
            format,
            &ordered,
            output,
            &self.shared,
        )?);
        Ok(true)
    }

    /// [`Self::ensure_session`] for AV1: the session follows the sequence header OBU, which key
    /// frames carry.
    fn ensure_av1_session(&mut self, temporal_unit: &[u8]) -> Result<bool, DecodeError> {
        let config = match Av1Config::from_temporal_unit(temporal_unit) {
            None => return Ok(self.session.is_some()),
            Some(Err(e)) => return Err(DecodeError::Backend(e.to_string())),
            Some(Ok(config)) => config,
        };
        if let Some(s) = &self.session {
            if s.params.len() == 1 && s.params[0] == config.sequence_header {
                return Ok(true);
            }
            tracing::debug!("VideoToolbox: AV1 sequence header changed, new session");
        }
        self.session = None;
        let header = &config.header;
        if !header.is_420() || header.bit_depth > 10 {
            return Err(DecodeError::Unsupported(format!(
                "AV1 profile {} at {} bits, not 4:2:0 8- or 10-bit",
                header.profile, header.bit_depth
            )));
        }
        let format = av1_format(&config)?;
        let params: [&[u8]; 1] = [&config.sequence_header];
        let output = OutputFormat {
            chroma: ChromaFormat::Yuv420,
            ten_bit: header.bit_depth == 10,
        };
        self.session = Some(create_session(
            Codec::Av1,
            format,
            &params,
            output,
            &self.shared,
        )?);
        Ok(true)
    }
}

/// The AV1 format description: the `av1C` record as a sample description extension atom, with
/// the frame size, bit depth, range and colour matrix from the sequence header.
fn av1_format(config: &Av1Config) -> Result<CFRetained<CMFormatDescription>, DecodeError> {
    let header = &config.header;
    let record = CFData::from_bytes(&config.record);
    let atom_key = CFString::from_static_str("av1C");
    let atoms = CFDictionary::<CFString, CFData>::from_slices(&[&atom_key], &[&record]);
    let bits = CFNumber::new_i32(i32::from(header.bit_depth));
    // SAFETY: CoreMedia's constant strings.
    let (atoms_key, bits_key, range_key, matrix_key) = unsafe {
        (
            kCMFormatDescriptionExtension_SampleDescriptionExtensionAtoms,
            kCMFormatDescriptionExtension_BitsPerComponent,
            kCMFormatDescriptionExtension_FullRangeVideo,
            kCMFormatDescriptionExtension_YCbCrMatrix,
        )
    };
    let mut keys: Vec<&CFString> = vec![atoms_key, bits_key, range_key];
    let mut values: Vec<&CFType> = vec![&atoms, &bits, CFBoolean::new(header.full_range)];
    // SAFETY: CoreMedia's constant strings.
    let matrix = unsafe {
        match header.matrix_coefficients {
            1 => Some(kCMFormatDescriptionYCbCrMatrix_ITU_R_709_2),
            5 | 6 => Some(kCMFormatDescriptionYCbCrMatrix_ITU_R_601_4),
            9 => Some(kCMFormatDescriptionYCbCrMatrix_ITU_R_2020),
            _ => None,
        }
    };
    if let Some(matrix) = matrix {
        keys.push(matrix_key);
        values.push(matrix);
    }
    let extensions = CFDictionary::<CFString, CFType>::from_slices(&keys, &values);
    let width = i32::try_from(header.max_width).unwrap_or(i32::MAX);
    let height = i32::try_from(header.max_height).unwrap_or(i32::MAX);
    let mut format: *const CMFormatDescription = ptr::null();
    // SAFETY: valid extensions (copied by the call) and a valid out pointer.
    let status = unsafe {
        CMVideoFormatDescriptionCreate(
            None,
            kCMVideoCodecType_AV1,
            width,
            height,
            Some(extensions.as_opaque()),
            NonNull::from(&mut format),
        )
    };
    match NonNull::new(format.cast_mut()) {
        // SAFETY: a Create function returned it, so we own one reference.
        Some(f) if status == 0 => Ok(unsafe { CFRetained::from_raw(f) }),
        _ => Err(status_error("CMVideoFormatDescriptionCreate", status)),
    }
}

/// The H.264 or HEVC format description from the parameter sets.
fn h26x_format(
    codec: Codec,
    params: &[&[u8]],
) -> Result<CFRetained<CMFormatDescription>, DecodeError> {
    let mut pointers: Vec<NonNull<u8>> = params
        .iter()
        .map(|p| NonNull::new(p.as_ptr().cast_mut()).expect("slice pointers are never null"))
        .collect();
    let mut sizes: Vec<usize> = params.iter().map(|p| p.len()).collect();
    let mut format: *const CMFormatDescription = ptr::null();
    let header_length = NAL_LENGTH_SIZE as c_int;
    // SAFETY: `pointers` and `sizes` hold `params.len()` entries each, pointing into slices that
    // outlive the call (the format description copies them); `format` is a valid out pointer.
    let status = unsafe {
        let pointers = NonNull::new_unchecked(pointers.as_mut_ptr());
        let sizes = NonNull::new_unchecked(sizes.as_mut_ptr());
        let out = NonNull::from(&mut format);
        match codec {
            Codec::H264 => CMVideoFormatDescriptionCreateFromH264ParameterSets(
                None,
                params.len(),
                pointers,
                sizes,
                header_length,
                out,
            ),
            Codec::Hevc => CMVideoFormatDescriptionCreateFromHEVCParameterSets(
                None,
                params.len(),
                pointers,
                sizes,
                header_length,
                None,
                out,
            ),
            Codec::Av1 => unreachable!("AV1 has no parameter sets; see av1_format"),
        }
    };
    match NonNull::new(format.cast_mut()) {
        // SAFETY: a Create function returned it, so we own one reference.
        Some(f) if status == 0 => Ok(unsafe { CFRetained::from_raw(f) }),
        _ => Err(status_error("CMVideoFormatDescriptionCreate", status)),
    }
}

/// The bi-planar, video range pixel format a session outputs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct OutputFormat {
    chroma: ChromaFormat,
    ten_bit: bool,
}

impl OutputFormat {
    const ALL: [OutputFormat; 4] = [
        OutputFormat::new(ChromaFormat::Yuv420, false),
        OutputFormat::new(ChromaFormat::Yuv420, true),
        OutputFormat::new(ChromaFormat::Yuv444, false),
        OutputFormat::new(ChromaFormat::Yuv444, true),
    ];

    const fn new(chroma: ChromaFormat, ten_bit: bool) -> Self {
        OutputFormat { chroma, ten_bit }
    }

    /// CoreVideo's pixel format type for it.
    fn pixel_format(self) -> u32 {
        match (self.chroma, self.ten_bit) {
            (ChromaFormat::Yuv420, false) => kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange,
            (ChromaFormat::Yuv420, true) => kCVPixelFormatType_420YpCbCr10BiPlanarVideoRange,
            (ChromaFormat::Yuv444, false) => kCVPixelFormatType_444YpCbCr8BiPlanarVideoRange,
            (ChromaFormat::Yuv444, true) => kCVPixelFormatType_444YpCbCr10BiPlanarVideoRange,
        }
    }

    fn from_pixel_format(pixel_format: u32) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|f| f.pixel_format() == pixel_format)
    }
}

/// Makes a session for `format` that outputs Metal-compatible pictures in `output`'s pixel format.
/// `params` are what the format was made from, kept to spot a change.
fn create_session(
    codec: Codec,
    format: CFRetained<CMFormatDescription>,
    params: &[&[u8]],
    output: OutputFormat,
    shared: &Arc<Shared>,
) -> Result<Session, DecodeError> {
    let pixel_format = CFNumber::new_i32(output.pixel_format() as i32);
    // SAFETY: the keys are CoreVideo's constant strings.
    let (format_key, metal_key) = unsafe {
        (
            kCVPixelBufferPixelFormatTypeKey,
            kCVPixelBufferMetalCompatibilityKey,
        )
    };
    let attributes = CFDictionary::<CFString, CFType>::from_slices(
        &[format_key, metal_key],
        &[&pixel_format, CFBoolean::new(true)],
    );

    let callback = VTDecompressionOutputCallbackRecord {
        decompressionOutputCallback: Some(on_decoded),
        decompressionOutputRefCon: Arc::as_ptr(shared).cast_mut().cast(),
    };
    let mut session: *mut VTDecompressionSession = ptr::null_mut();
    // SAFETY: valid format and attributes; the callback record is copied by the call, and its
    // ref-con stays valid because the decoder keeps `shared` alive until the session is
    // invalidated (field order and `Session::drop`).
    let status = unsafe {
        VTDecompressionSession::create(
            None,
            &format,
            None,
            Some(attributes.as_opaque()),
            &callback,
            NonNull::from(&mut session),
        )
    };
    let session = match NonNull::new(session) {
        // SAFETY: a Create function returned it, so we own one reference.
        Some(s) if status == 0 => unsafe { CFRetained::from_raw(s) },
        _ => return Err(status_error("VTDecompressionSessionCreate", status)),
    };
    tracing::debug!("VideoToolbox session for {codec:?}, {output:?}");
    Ok(Session {
        session,
        format,
        params: params.iter().map(|p| p.to_vec()).collect(),
    })
}

/// The session's output callback: queues the picture (or the error) for `receive`.
unsafe extern "C-unwind" fn on_decoded(
    refcon: *mut c_void,
    _frame_refcon: *mut c_void,
    status: i32,
    flags: VTDecodeInfoFlags,
    image: *mut CVImageBuffer,
    pts: CMTime,
    _duration: CMTime,
) {
    // SAFETY: the ref-con is the decoder's `Arc<Shared>`, alive while the session is.
    let shared = unsafe { &*refcon.cast::<Shared>() };
    let item = if status != 0 {
        Err(format!("VideoToolbox decode failed: OSStatus {status}"))
    } else if flags.contains(VTDecodeInfoFlags::FrameDropped) {
        return;
    } else if let Some(image) = NonNull::new(image) {
        // SAFETY: the image buffer is valid for the callback; retaining keeps it past it.
        let buffer = unsafe { CFRetained::retain(image) };
        Ok(Decoded {
            buffer: PixelBuffer(buffer),
            pts: pts.value,
        })
    } else {
        return;
    };
    if let Ok(mut queue) = shared.queue.lock() {
        queue.push_back(item);
    }
}

/// Wraps length-prefixed sample data in a `CMSampleBuffer` for `format`.
fn sample_buffer(
    data: &[u8],
    format: &CMFormatDescription,
    pts: i64,
) -> Result<CFRetained<CMSampleBuffer>, DecodeError> {
    let mut block: *mut CMBlockBuffer = ptr::null_mut();
    // SAFETY: a null memory block with the default allocator makes CoreMedia allocate `len`
    // bytes now (AssureMemoryNow), which `replace_data_bytes` then fills from `data`.
    let block = unsafe {
        let status = CMBlockBuffer::create_with_memory_block(
            None,
            ptr::null_mut(),
            data.len(),
            None,
            ptr::null(),
            0,
            data.len(),
            kCMBlockBufferAssureMemoryNowFlag,
            NonNull::from(&mut block),
        );
        let block = match NonNull::new(block) {
            Some(b) if status == 0 => CFRetained::from_raw(b),
            _ => return Err(status_error("CMBlockBufferCreateWithMemoryBlock", status)),
        };
        let source = NonNull::new_unchecked(data.as_ptr().cast_mut()).cast::<c_void>();
        let status = CMBlockBuffer::replace_data_bytes(source, &block, 0, data.len());
        if status != 0 {
            return Err(status_error("CMBlockBufferReplaceDataBytes", status));
        }
        block
    };
    let invalid = CMTime {
        value: 0,
        timescale: 0,
        flags: CMTimeFlags::empty(),
        epoch: 0,
    };
    let timing = CMSampleTimingInfo {
        duration: invalid,
        presentationTimeStamp: CMTime {
            value: pts,
            timescale: PTS_TIMESCALE,
            flags: CMTimeFlags::Valid,
            epoch: 0,
        },
        decodeTimeStamp: invalid,
    };
    let size = data.len();
    let mut sample: *mut CMSampleBuffer = ptr::null_mut();
    // SAFETY: one sample with one timing entry and one size entry, all valid for the call.
    let status = unsafe {
        CMSampleBuffer::create_ready(
            None,
            Some(&block),
            Some(format),
            1,
            1,
            &timing,
            1,
            &size,
            NonNull::from(&mut sample),
        )
    };
    match NonNull::new(sample) {
        // SAFETY: a Create function returned it, so we own one reference.
        Some(s) if status == 0 => Ok(unsafe { CFRetained::from_raw(s) }),
        _ => Err(status_error("CMSampleBufferCreateReady", status)),
    }
}

impl VideoDecoder for VideoToolboxDecoder {
    fn backend(&self) -> &'static str {
        "videotoolbox"
    }

    fn is_hardware(&self) -> bool {
        true
    }

    fn send(&mut self, frame: &EncodedFrame<'_>) -> Result<(), DecodeError> {
        if self.shared.queue.lock().map_or(0, |q| q.len()) >= QUEUE_LIMIT {
            return Err(DecodeError::Full);
        }
        self.flushed = false;
        if !self.ensure_session(frame.data)? {
            tracing::trace!("VideoToolbox: waiting for a key frame with parameter sets");
            return Ok(());
        }
        // AV1 temporal units go in as they came; H.264 and HEVC become length-prefixed.
        let data = match self.config.codec {
            Codec::Av1 => Cow::Borrowed(frame.data),
            codec => Cow::Owned(length_prefixed(codec, frame.data)),
        };
        if data.is_empty() {
            return Ok(());
        }
        let session = self.session.as_ref().expect("ensure_session made one");
        let sample = sample_buffer(&data, &session.format, frame.pts)?;
        let mut info = VTDecodeInfoFlags::empty();
        // SAFETY: valid session and sample; synchronous decode (no flags), so the output
        // callback has run when this returns.
        let status = unsafe {
            session.session.decode_frame(
                &sample,
                VTDecodeFrameFlags::empty(),
                ptr::null_mut(),
                &mut info,
            )
        };
        if status != 0 {
            return Err(status_error("VTDecompressionSessionDecodeFrame", status));
        }
        Ok(())
    }

    fn receive(&mut self) -> Result<Option<DecodedFrame>, DecodeError> {
        let next = self
            .shared
            .queue
            .lock()
            .map_err(|_| DecodeError::Backend("VideoToolbox output queue poisoned".into()))?
            .pop_front();
        match next {
            None => Ok(None),
            Some(Err(e)) => Err(DecodeError::Backend(e)),
            Some(Ok(decoded)) => {
                let format = frame_format(&decoded.buffer.0)?;
                Ok(Some(DecodedFrame::Gpu(GpuFrame {
                    format,
                    pts: Some(decoded.pts),
                    surface: Box::new(VideoToolboxFrame {
                        buffer: decoded.buffer,
                        format,
                        pts: decoded.pts,
                    }),
                })))
            }
        }
    }

    fn flush(&mut self) -> Result<(), DecodeError> {
        if self.flushed {
            return Ok(());
        }
        self.flushed = true;
        if let Some(s) = &self.session {
            // SAFETY: valid session.
            let status = unsafe {
                let status = s.session.finish_delayed_frames();
                if status == 0 {
                    s.session.wait_for_asynchronous_frames()
                } else {
                    status
                }
            };
            if status != 0 {
                return Err(status_error(
                    "VTDecompressionSessionFinishDelayedFrames",
                    status,
                ));
            }
        }
        Ok(())
    }

    fn reset(&mut self) {
        // The session holds reference pictures; after packet loss the next key frame brings
        // parameter sets and a new session starts from it.
        self.session = None;
        if let Ok(mut q) = self.shared.queue.lock() {
            q.clear();
        }
        self.flushed = false;
    }
}

/// The frame format of a decoded `CVPixelBuffer`, from its pixel format type and size.
fn frame_format(buffer: &CVPixelBuffer) -> Result<FrameFormat, DecodeError> {
    let pixel_format = CVPixelBufferGetPixelFormatType(buffer);
    let Some(output) = OutputFormat::from_pixel_format(pixel_format) else {
        return Err(DecodeError::Unsupported(format!(
            "VideoToolbox gave pixel format {pixel_format:#010x}"
        )));
    };
    Ok(FrameFormat {
        width: CVPixelBufferGetWidth(buffer) as u32,
        height: CVPixelBufferGetHeight(buffer) as u32,
        chroma: output.chroma,
        bit_depth: if output.ten_bit { 10 } else { 8 },
        color_space: color_space(buffer),
        // Video range is what the session asks for.
        full_range: false,
    })
}

/// The colour matrix VideoToolbox attached to the picture (from the stream's VUI), or
/// `Unspecified` when it attached none or one not listed here.
fn color_space(buffer: &CVPixelBuffer) -> ColorSpace {
    // SAFETY: valid buffer and CoreVideo's constant key; a null mode pointer is allowed.
    let matrix = unsafe { buffer.attachment(kCVImageBufferYCbCrMatrixKey, ptr::null_mut()) };
    let Some(matrix) = matrix else {
        return ColorSpace::Unspecified;
    };
    let Some(matrix) = matrix.downcast_ref::<CFString>() else {
        return ColorSpace::Unspecified;
    };
    // SAFETY: CoreVideo's constant strings.
    let known = unsafe {
        [
            (kCVImageBufferYCbCrMatrix_ITU_R_709_2, ColorSpace::Bt709),
            (kCVImageBufferYCbCrMatrix_ITU_R_601_4, ColorSpace::Bt601),
            (kCVImageBufferYCbCrMatrix_ITU_R_2020, ColorSpace::Bt2020),
        ]
    };
    known
        .into_iter()
        .find(|(key, _)| *key == matrix)
        .map_or(ColorSpace::Unspecified, |(_, space)| space)
}

/// A picture VideoToolbox decoded, still in its `CVPixelBuffer`.
struct VideoToolboxFrame {
    buffer: PixelBuffer,
    format: FrameFormat,
    pts: i64,
}

impl HardwareFrame for VideoToolboxFrame {
    fn kind(&self) -> SurfaceKind {
        SurfaceKind::VideoToolbox
    }

    fn raw_surface(&self) -> Option<RawSurface> {
        Some(RawSurface::CvPixelBuffer(
            CFRetained::as_ptr(&self.buffer.0).as_ptr().cast(),
        ))
    }

    /// Locks the buffer read-only and copies its Y and CbCr planes, rows packed tightly. Full-size CbCr (4:4:4)
    /// is then split into Cb and Cr, as the renderer draws 4:4:4 from three planes.
    fn download(&self) -> Result<CpuFrame, DecodeError> {
        let buffer: &CVPixelBuffer = &self.buffer.0;
        if CVPixelBufferGetPlaneCount(buffer) != 2 {
            return Err(DecodeError::Unsupported(
                "VideoToolbox picture is not bi-planar".into(),
            ));
        }
        // SAFETY: valid buffer; unlocked below with the same flags.
        let status =
            unsafe { CVPixelBufferLockBaseAddress(buffer, CVPixelBufferLockFlags::ReadOnly) };
        if status != kCVReturnSuccess {
            return Err(status_error("CVPixelBufferLockBaseAddress", status));
        }
        // SAFETY: locked above, and unlocked only after the last use of these views.
        let views = unsafe { (plane_view(buffer, 0), plane_view(buffer, 1)) };
        let copied = match views {
            (Some(y), Some(cbcr)) => Some(self.copy_planes(y, cbcr)),
            _ => None,
        };
        // SAFETY: locked above with these flags.
        unsafe { CVPixelBufferUnlockBaseAddress(buffer, CVPixelBufferLockFlags::ReadOnly) };
        let Some((layout, planes)) = copied else {
            return Err(DecodeError::Backend(
                "VideoToolbox picture has no plane address".into(),
            ));
        };
        Ok(CpuFrame {
            format: self.format,
            layout,
            planes,
            pts: Some(self.pts),
        })
    }
}

impl VideoToolboxFrame {
    /// The planes the renderer draws, copied from the picture's Y and interleaved CbCr planes.
    fn copy_planes(&self, y: PlaneView, cbcr: PlaneView) -> (CpuLayout, Vec<CpuPlane>) {
        let ten_bit = self.format.bit_depth == 10;
        let bps = if ten_bit { 2 } else { 1 };
        match (self.format.chroma, ten_bit) {
            (ChromaFormat::Yuv420, _) => {
                let layout = if ten_bit {
                    CpuLayout::P010
                } else {
                    CpuLayout::Nv12
                };
                (layout, vec![packed(y, bps), packed(cbcr, bps * 2)])
            }
            (ChromaFormat::Yuv444, true) => {
                let [cb, cr] = split_cbcr_10(cbcr);
                (CpuLayout::I444P10, vec![luma_10_to_low_bits(y), cb, cr])
            }
            (ChromaFormat::Yuv444, false) => {
                let [cb, cr] = split_cbcr_8(cbcr);
                (CpuLayout::I444, vec![packed(y, bps), cb, cr])
            }
        }
    }
}

/// Plane `index` of a picture where it lies, or `None` when it has no address.
///
/// # Safety
/// The buffer's base address must be locked for as long as the view is used.
unsafe fn plane_view(buffer: &CVPixelBuffer, index: usize) -> Option<PlaneView<'_>> {
    let base = CVPixelBufferGetBaseAddressOfPlane(buffer, index);
    if base.is_null() {
        return None;
    }
    let stride = CVPixelBufferGetBytesPerRowOfPlane(buffer, index);
    let height = CVPixelBufferGetHeightOfPlane(buffer, index);
    Some(PlaneView {
        // SAFETY: while locked, the plane is `stride * height` readable bytes at `base`.
        data: unsafe { std::slice::from_raw_parts(base.cast::<u8>(), stride * height) },
        stride,
        width: CVPixelBufferGetWidthOfPlane(buffer, index) as u32,
        height: height as u32,
    })
}

/// A copy of a plane with its rows packed tightly, `bytes_per_position` bytes for each position in a row.
fn packed(plane: PlaneView, bytes_per_position: usize) -> CpuPlane {
    let row_bytes = (plane.width as usize * bytes_per_position).min(plane.stride);
    CpuPlane {
        data: pack_rows(plane.data, plane.stride, row_bytes, plane.height as usize),
        stride: row_bytes,
        width: plane.width,
        height: plane.height,
    }
}
