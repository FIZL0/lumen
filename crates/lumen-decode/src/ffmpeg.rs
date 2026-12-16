//! The FFmpeg backend: software decode everywhere, VA-API on Linux and D3D11VA on Windows.

use std::ffi::c_void;
use std::ptr;
use std::sync::Once;

use ff::ffi;
use ffmpeg_next as ff;

use crate::{
    Acceleration, ChromaFormat, Codec, ColorSpace, CpuFrame, CpuLayout, CpuPlane, DecodeError,
    DecodedFrame, DecoderConfig, EncodedFrame, FrameFormat, GpuFrame, HardwareFrame, RawSurface,
    SurfaceKind, VideoDecoder, packed::Packed444,
};

/// The hardware device type this platform's FFmpeg backend uses, if any.
#[derive(Clone, Copy, Debug)]
struct HwApi {
    device: ffi::AVHWDeviceType,
    pixel: ffi::AVPixelFormat,
    kind: SurfaceKind,
    name: &'static str,
}

#[cfg(target_os = "linux")]
const HW_API: Option<HwApi> = Some(HwApi {
    device: ffi::AVHWDeviceType::AV_HWDEVICE_TYPE_VAAPI,
    pixel: ffi::AVPixelFormat::AV_PIX_FMT_VAAPI,
    kind: SurfaceKind::Vaapi,
    name: "ffmpeg-vaapi",
});

#[cfg(target_os = "windows")]
const HW_API: Option<HwApi> = Some(HwApi {
    device: ffi::AVHWDeviceType::AV_HWDEVICE_TYPE_D3D11VA,
    pixel: ffi::AVPixelFormat::AV_PIX_FMT_D3D11,
    kind: SurfaceKind::D3d11,
    name: "ffmpeg-d3d11va",
});

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
const HW_API: Option<HwApi> = None;

fn init() {
    static INIT: Once = Once::new();
    INIT.call_once(|| {
        let _ = ff::init();
        ff::util::log::set_level(ff::util::log::Level::Error);
    });
}

fn backend_err(what: &str, e: ff::Error) -> DecodeError {
    DecodeError::Backend(format!("{what}: {e}"))
}

/// Picks the hardware pixel format when FFmpeg offers it, FFmpeg's default otherwise (which falls
/// back to software). The wanted format is stored in the context's `opaque` field.
unsafe extern "C" fn get_format(
    ctx: *mut ffi::AVCodecContext,
    formats: *const ffi::AVPixelFormat,
) -> ffi::AVPixelFormat {
    // SAFETY: FFmpeg passes a valid context and a list ended by AV_PIX_FMT_NONE.
    unsafe {
        let wanted = (*ctx).opaque as usize as i32;
        let mut p = formats;
        while *p != ffi::AVPixelFormat::AV_PIX_FMT_NONE {
            if *p as i32 == wanted {
                return *p;
            }
            p = p.add(1);
        }
        // Expected, not a fault: the device has no profile for this stream (VA-API on AMD GPUs decodes no
        // 4:4:4, for one). `receive` says so once at info, with the stream's format.
        tracing::debug!("hardware pixel format not offered; decoding in software");
        ffi::avcodec_default_get_format(ctx, formats)
    }
}

/// A decoder built on FFmpeg's libavcodec.
pub struct FfmpegDecoder {
    decoder: ff::decoder::Video,
    hw: Option<HwApi>,
    /// Owned reference to the hardware device context (null in software).
    hw_device: *mut ffi::AVBufferRef,
    /// True once FFmpeg chose software for this stream although a hardware device is open.
    fell_back: bool,
}

// SAFETY: the codec context and device reference are only used through `&mut self`, from one thread
// at a time; FFmpeg contexts may move between threads.
unsafe impl Send for FfmpegDecoder {}

impl Drop for FfmpegDecoder {
    fn drop(&mut self) {
        if !self.hw_device.is_null() {
            // SAFETY: we own this reference; the codec context holds its own.
            unsafe { ffi::av_buffer_unref(&mut self.hw_device) };
        }
    }
}

impl FfmpegDecoder {
    /// Opens a decoder for `config`. With [`Acceleration::Auto`] a missing hardware device falls back
    /// to software.
    pub fn open(config: DecoderConfig) -> Result<Self, DecodeError> {
        init();
        let id = match config.codec {
            Codec::H264 => ff::codec::Id::H264,
            Codec::Hevc => ff::codec::Id::HEVC,
            Codec::Av1 => ff::codec::Id::AV1,
        };
        let codec = ff::decoder::find(id).ok_or_else(|| {
            DecodeError::Unsupported(format!("FFmpeg has no {:?} decoder", config.codec))
        })?;
        let mut ctx = ff::codec::Context::new_with_codec(codec);
        // Slice threads only: frame threads would hold frames back.
        ctx.set_threading(ff::threading::Config {
            kind: ff::threading::Type::Slice,
            count: 0,
        });

        let (hw, hw_device) = match (config.acceleration, HW_API) {
            (Acceleration::Software, _) => (None, ptr::null_mut()),
            (Acceleration::Hardware, None) => {
                return Err(DecodeError::Unsupported(
                    "no hardware decoder for FFmpeg on this platform".into(),
                ));
            }
            (accel, Some(api)) => match create_device(api) {
                Ok(device) => (Some(api), device),
                Err(e) if accel == Acceleration::Hardware => return Err(e),
                Err(e) => {
                    tracing::info!("{}: {e}; decoding in software", api.name);
                    (None, ptr::null_mut())
                }
            },
            (Acceleration::Auto, None) => (None, ptr::null_mut()),
        };

        // SAFETY: the context is not opened yet; these fields are ours to set before opening.
        unsafe {
            let raw = ctx.as_mut_ptr();
            (*raw).flags |= ffi::AV_CODEC_FLAG_LOW_DELAY as i32;
            if let Some(api) = hw {
                (*raw).hw_device_ctx = ffi::av_buffer_ref(hw_device);
                (*raw).opaque = api.pixel as i32 as usize as *mut c_void;
                (*raw).get_format = Some(get_format);
            }
        }
        let decoder = ctx.decoder().video().map_err(|e| {
            if !hw_device.is_null() {
                let mut d = hw_device;
                // SAFETY: we own this reference.
                unsafe { ffi::av_buffer_unref(&mut d) };
            }
            backend_err("opening the decoder", e)
        })?;
        Ok(FfmpegDecoder {
            decoder,
            hw,
            hw_device,
            fell_back: false,
        })
    }

    fn convert(&self, frame: ff::frame::Video) -> Result<DecodedFrame, DecodeError> {
        if let Some(api) = self.hw
            && frame.format() == ff::format::Pixel::from(api.pixel)
        {
            let format = gpu_format(&frame, &self.decoder);
            return Ok(DecodedFrame::Gpu(GpuFrame {
                format,
                pts: frame.pts(),
                surface: Box::new(FfmpegHwFrame {
                    frame,
                    kind: api.kind,
                }),
            }));
        }
        cpu_frame(&frame).map(DecodedFrame::Cpu)
    }
}

fn create_device(api: HwApi) -> Result<*mut ffi::AVBufferRef, DecodeError> {
    let mut device = ptr::null_mut();
    // SAFETY: FFmpeg writes a new reference into `device` on success.
    let r = unsafe {
        ffi::av_hwdevice_ctx_create(&mut device, api.device, ptr::null(), ptr::null_mut(), 0)
    };
    if r < 0 || device.is_null() {
        return Err(DecodeError::Unsupported(format!(
            "{}: no device ({})",
            api.name,
            ff::Error::from(r)
        )));
    }
    Ok(device)
}

impl VideoDecoder for FfmpegDecoder {
    fn backend(&self) -> &'static str {
        match self.hw {
            Some(h) if !self.fell_back => h.name,
            _ => "ffmpeg-software",
        }
    }

    fn is_hardware(&self) -> bool {
        self.hw.is_some() && !self.fell_back
    }

    fn send(&mut self, frame: &EncodedFrame<'_>) -> Result<(), DecodeError> {
        let mut packet = ff::Packet::copy(frame.data);
        packet.set_pts(Some(frame.pts));
        match self.decoder.send_packet(&packet) {
            Ok(()) => Ok(()),
            Err(ff::Error::Other { errno }) if errno == ff::util::error::EAGAIN => {
                Err(DecodeError::Full)
            }
            Err(e) => Err(backend_err("sending a frame", e)),
        }
    }

    fn receive(&mut self) -> Result<Option<DecodedFrame>, DecodeError> {
        let mut frame = ff::frame::Video::empty();
        match self.decoder.receive_frame(&mut frame) {
            Ok(()) => {
                // FFmpeg may pick software in get_format (say, a profile the device cannot decode).
                if let Some(api) = self.hw {
                    let on_gpu = frame.format() == ff::format::Pixel::from(api.pixel);
                    if !on_gpu && !self.fell_back {
                        let desc = frame.format().descriptor();
                        let format = desc.map_or("unknown", |d| d.name());
                        // Few devices decode 4:4:4, so that fallback is expected; a 4:2:0 one means the
                        // driver or FFmpeg build lost a profile it should have.
                        if desc.is_some_and(|d| d.log2_chroma_w() == 0 && d.log2_chroma_h() == 0) {
                            tracing::info!(
                                "{}: the device cannot decode this 4:4:4 stream ({format}); decoding in software",
                                api.name
                            );
                        } else {
                            tracing::warn!(
                                "{}: the device cannot decode this stream ({format}); decoding in software",
                                api.name
                            );
                        }
                    }
                    self.fell_back = !on_gpu;
                }
                self.convert(frame).map(Some)
            }
            Err(ff::Error::Other { errno }) if errno == ff::util::error::EAGAIN => Ok(None),
            Err(ff::Error::Eof) => Ok(None),
            Err(e) => Err(backend_err("receiving a frame", e)),
        }
    }

    fn flush(&mut self) -> Result<(), DecodeError> {
        self.decoder
            .send_eof()
            .map_err(|e| backend_err("flushing", e))
    }

    fn reset(&mut self) {
        self.decoder.flush();
    }
}

fn color_info(frame: &ff::frame::Video) -> (ColorSpace, bool) {
    use ff::color::Space;
    let space = match frame.color_space() {
        Space::BT709 => ColorSpace::Bt709,
        Space::BT470BG | Space::SMPTE170M => ColorSpace::Bt601,
        Space::BT2020NCL | Space::BT2020CL => ColorSpace::Bt2020,
        _ => ColorSpace::Unspecified,
    };
    let full = frame.color_range() == ff::color::Range::JPEG
        || matches!(
            frame.format(),
            ff::format::Pixel::YUVJ420P | ff::format::Pixel::YUVJ444P
        );
    (space, full)
}

fn layout_of(pixel: ff::format::Pixel) -> Option<CpuLayout> {
    use ff::format::Pixel;
    Some(match pixel {
        Pixel::YUV420P | Pixel::YUVJ420P => CpuLayout::I420,
        Pixel::YUV420P10LE => CpuLayout::I420P10,
        Pixel::NV12 => CpuLayout::Nv12,
        Pixel::P010LE => CpuLayout::P010,
        Pixel::YUV444P | Pixel::YUVJ444P => CpuLayout::I444,
        Pixel::YUV444P10LE => CpuLayout::I444P10,
        // A packed 4:4:4 download is unpacked into a planar layout (see cpu_frame).
        _ => return packed_of(pixel).map(Packed444::cpu_layout),
    })
}

/// The packed 4:4:4 layout of `pixel`, by FFmpeg's name for it: the names do not depend on which FFmpeg
/// version the bindings were built against.
fn packed_of(pixel: ff::format::Pixel) -> Option<Packed444> {
    Packed444::from_ffmpeg_name(pixel.descriptor()?.name())
}

fn format_of(width: u32, height: u32, layout: CpuLayout, frame: &ff::frame::Video) -> FrameFormat {
    let (color_space, full_range) = color_info(frame);
    let (chroma, bit_depth) = match layout {
        CpuLayout::I420 | CpuLayout::Nv12 => (ChromaFormat::Yuv420, 8),
        CpuLayout::I420P10 | CpuLayout::P010 => (ChromaFormat::Yuv420, 10),
        CpuLayout::I444 => (ChromaFormat::Yuv444, 8),
        CpuLayout::I444P10 => (ChromaFormat::Yuv444, 10),
    };
    FrameFormat {
        width,
        height,
        chroma,
        bit_depth,
        color_space,
        full_range,
    }
}

/// The format of a hardware frame, from the software format of its surface pool.
fn gpu_format(frame: &ff::frame::Video, decoder: &ff::decoder::Video) -> FrameFormat {
    // SAFETY: a hardware frame carries a valid hw_frames_ctx describing its pool; without one, the
    // codec context's software pixel format says what the surfaces hold.
    let sw = unsafe {
        let ctx = (*frame.as_ptr()).hw_frames_ctx;
        if ctx.is_null() {
            (*decoder.as_ptr()).sw_pix_fmt
        } else {
            (*((*ctx).data as *const ffi::AVHWFramesContext)).sw_format
        }
    };
    let layout = layout_of(ff::format::Pixel::from(sw)).unwrap_or(CpuLayout::Nv12);
    format_of(decoder.width(), decoder.height(), layout, frame)
}

/// Copies a software frame out of FFmpeg.
fn cpu_frame(frame: &ff::frame::Video) -> Result<CpuFrame, DecodeError> {
    if let Some(packed) = packed_of(frame.format()) {
        // The hardware's packed 4:4:4 (VA-API XYUV/Y410, D3D11 AYUV/Y410): one plane in, three out.
        let (w, h) = (frame.width(), frame.height());
        let layout = packed.cpu_layout();
        let stride = frame.stride(0);
        let src = frame.data(0);
        let len = (h as usize - 1) * stride + w as usize * 4;
        return Ok(CpuFrame {
            format: format_of(w, h, layout, frame),
            layout,
            planes: packed.unpack(&src[..len], stride, w, h),
            pts: frame.pts(),
        });
    }
    let layout = layout_of(frame.format())
        .ok_or_else(|| DecodeError::Unsupported(format!("pixel format {:?}", frame.format())))?;
    let (w, h) = (frame.width(), frame.height());
    let planes = (0..frame.planes())
        .map(|i| {
            let (pw, ph) = (frame.plane_width(i), frame.plane_height(i));
            let stride = frame.stride(i);
            let row = pw as usize
                * layout.bytes_per_sample()
                * if layout.is_semi_planar() && i == 1 {
                    2
                } else {
                    1
                };
            let src = frame.data(i);
            // Keep FFmpeg's stride, but drop padding after the last row.
            let len = (ph as usize - 1) * stride + row;
            CpuPlane {
                data: src[..len].to_vec(),
                stride,
                width: pw,
                height: ph,
            }
        })
        .collect();
    Ok(CpuFrame {
        format: format_of(w, h, layout, frame),
        layout,
        planes,
        pts: frame.pts(),
    })
}

/// A frame that stays in a VA-API or D3D11 surface.
struct FfmpegHwFrame {
    frame: ff::frame::Video,
    kind: SurfaceKind,
}

// SAFETY: the frame holds reference-counted FFmpeg buffers, which are thread safe.
unsafe impl Send for FfmpegHwFrame {}

impl HardwareFrame for FfmpegHwFrame {
    fn kind(&self) -> SurfaceKind {
        self.kind
    }

    fn raw_surface(&self) -> Option<RawSurface> {
        // SAFETY: for VA-API, data[3] holds the VASurfaceID; for D3D11, data[0] the texture and
        // data[1] the array index (FFmpeg's documented hardware frame layout).
        unsafe {
            let f = &*self.frame.as_ptr();
            match self.kind {
                SurfaceKind::Vaapi => Some(RawSurface::Vaapi {
                    surface_id: f.data[3] as usize as u32,
                }),
                SurfaceKind::D3d11 => Some(RawSurface::D3d11 {
                    texture: f.data[0] as *mut c_void,
                    array_index: f.data[1] as usize,
                }),
                _ => None,
            }
        }
    }

    fn download(&self) -> Result<CpuFrame, DecodeError> {
        let mut sw = ff::frame::Video::empty();
        // SAFETY: both frames are valid; FFmpeg allocates the destination buffers.
        let r = unsafe { ffi::av_hwframe_transfer_data(sw.as_mut_ptr(), self.frame.as_ptr(), 0) };
        if r < 0 {
            return Err(backend_err(
                "downloading a hardware frame",
                ff::Error::from(r),
            ));
        }
        sw.set_pts(self.frame.pts());
        let mut cpu = cpu_frame(&sw)?;
        let (space, full) = color_info(&self.frame);
        cpu.format.color_space = space;
        cpu.format.full_range = full;
        Ok(cpu)
    }
}
