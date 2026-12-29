//! The wgpu presenter: uploads a [`YuvFrame`], converts it to RGB and draws it into a target.

use std::collections::HashMap;
use std::ops::Range;

use bytemuck::{Pod, Zeroable};

use wgpu::util::DeviceExt;

use crate::color::ConversionMatrix;
use crate::frame::{FrameError, PixelLayout, YuvFrame};
use crate::placement::{Filter, Placement, Rotation, ScalingMode, Zoom};
use crate::slide::Slide;

/// Format of the converted picture: 16-bit float keeps 10-bit sources exact enough.
const PICTURE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ConvertParams {
    rows: [[f32; 4]; 3],
    flags: [u32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PresentParams {
    flags: [u32; 4],
    /// The part of the picture drawn: x, y, width, height as fractions of its on-screen size.
    crop: [f32; 4],
}

/// The textures for one frame size and layout.
struct Planes {
    width: u32,
    height: u32,
    layout: PixelLayout,
    textures: Vec<wgpu::Texture>,
    picture: wgpu::Texture,
    picture_view: wgpu::TextureView,
    convert_group: wgpu::BindGroup,
}

/// Converts YUV frames to RGB on the GPU and draws them, 1:1 when the picture matches the target,
/// letterboxed otherwise.
pub struct Presenter {
    device: wgpu::Device,
    queue: wgpu::Queue,
    module: wgpu::ShaderModule,
    convert_layout: wgpu::BindGroupLayout,
    present_layout: wgpu::BindGroupLayout,
    convert_pipeline: wgpu::RenderPipeline,
    present_pipelines: HashMap<wgpu::TextureFormat, wgpu::RenderPipeline>,
    convert_params: wgpu::Buffer,
    nearest: wgpu::Sampler,
    linear: wgpu::Sampler,
    planes: Option<Planes>,
    /// How a picture that does not match the target is scaled.
    pub scaling: ScalingMode,
    /// How the picture is turned on screen.
    pub rotation: Rotation,
    /// When set, a landscape picture in a portrait target (or the other way round) is turned a
    /// quarter clockwise, and `rotation` is ignored.
    pub auto_rotate: bool,
    /// Picture zoom over the fit (pinch to zoom on a phone); [`Zoom::FIT`] draws the plain fit.
    pub zoom: Zoom,
    /// The picture slid above a phone's soft keyboard; [`Slide::NONE`] leaves it in the full window.
    pub slide: Slide,
    /// The rows of the target nothing lies over, for a picture that would reach under it
    /// ([`Placement::compute_clear`]); `None` when the whole target is clear.
    pub clear: Option<Range<u32>>,
}

impl Presenter {
    /// Builds the pipelines. `device` and `queue` are cheap handles that the presenter keeps a copy of.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("lumen-render shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });
        let uniform = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let texture = |binding, sample_type| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let convert_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("lumen-render convert"),
            entries: &[
                uniform(0),
                texture(1, wgpu::TextureSampleType::Uint),
                texture(2, wgpu::TextureSampleType::Uint),
                texture(3, wgpu::TextureSampleType::Uint),
            ],
        });
        let present_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("lumen-render present"),
            entries: &[
                uniform(0),
                texture(1, wgpu::TextureSampleType::Float { filterable: true }),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let convert_pipeline = make_pipeline(
            device,
            &module,
            &convert_layout,
            "fs_convert",
            PICTURE_FORMAT,
        );
        let buffer = |label, size| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let sampler = |filter| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("lumen-render picture"),
                address_mode_u: wgpu::AddressMode::ClampToEdge,
                address_mode_v: wgpu::AddressMode::ClampToEdge,
                mag_filter: filter,
                min_filter: filter,
                ..Default::default()
            })
        };
        Presenter {
            device: device.clone(),
            queue: queue.clone(),
            convert_pipeline,
            present_pipelines: HashMap::new(),
            convert_params: buffer(
                "lumen-render convert params",
                size_of::<ConvertParams>() as u64,
            ),
            nearest: sampler(wgpu::FilterMode::Nearest),
            linear: sampler(wgpu::FilterMode::Linear),
            module,
            convert_layout,
            present_layout,
            planes: None,
            scaling: ScalingMode::default(),
            rotation: Rotation::default(),
            auto_rotate: false,
            zoom: Zoom::FIT,
            slide: Slide::NONE,
            clear: None,
        }
    }

    /// Size of the last uploaded frame, if any.
    pub fn frame_size(&self) -> Option<(u32, u32)> {
        self.planes.as_ref().map(|p| (p.width, p.height))
    }

    /// Uploads a frame and converts it to RGB. The converted picture is kept until the next upload,
    /// so [`Presenter::render`] can redraw it (after a resize, say) without a new frame.
    pub fn upload(&mut self, frame: &YuvFrame<'_>) -> Result<(), FrameError> {
        frame.validate()?;
        let fits = self.planes.as_ref().is_some_and(|p| {
            (p.width, p.height, p.layout) == (frame.width, frame.height, frame.layout)
        });
        if !fits {
            self.planes = Some(self.make_planes(frame.width, frame.height, frame.layout));
        }
        let planes = self.planes.as_ref().expect("planes were just made");
        for (i, (texture, plane)) in planes.textures.iter().zip(frame.planes).enumerate() {
            let (w, h, _) = frame.layout.plane_size(i, frame.width, frame.height);
            self.queue.write_texture(
                texture.as_image_copy(),
                plane.data,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(plane.stride),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
            );
        }
        let layout = frame.layout;
        let params = ConvertParams {
            rows: ConversionMatrix::new(frame.matrix, frame.range, layout.bit_depth()).rows,
            flags: [
                layout.shift(),
                u32::from(layout.is_interleaved()),
                u32::from(layout.is_subsampled()),
                0,
            ],
        };
        self.queue
            .write_buffer(&self.convert_params, 0, bytemuck::bytes_of(&params));

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("lumen-render convert"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("lumen-render convert"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &planes.picture_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.convert_pipeline);
            pass.set_bind_group(0, &planes.convert_group, &[]);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit([encoder.finish()]);
        Ok(())
    }

    /// Where the current picture goes in a target of `target_size`, zoomed in by [`Self::zoom`]
    /// and slid by [`Self::slide`].
    pub fn placement(&self, target_size: (u32, u32)) -> Option<Placement> {
        let fit = self.fit_placement(target_size)?;
        let mut p = self.slide.apply(self.zoom, fit, target_size);
        if !self.zoom.is_fit() && self.scaling != ScalingMode::Nearest {
            // Zoomed by a fraction, sharp pixels come out uneven: smooth them.
            p.filter = Filter::Linear;
        }
        Some(p)
    }

    /// Where the current picture goes in a target of `target_size` with no zoom: the fit that
    /// [`Self::zoom`] is over.
    pub fn fit_placement(&self, target_size: (u32, u32)) -> Option<Placement> {
        let size = self.frame_size()?;
        let rotation = if self.auto_rotate {
            Rotation::to_fit(size, target_size)
        } else {
            self.rotation
        };
        Some(match self.clear.clone() {
            Some(clear) => Placement::compute_clear(size, target_size, clear, self.scaling, rotation),
            None => Placement::compute(size, target_size, self.scaling, rotation),
        })
    }

    /// Records drawing the current picture into `target` (a view of a texture of `target_format` and
    /// `target_size`, such as a surface texture): the window is cleared to black and the picture goes
    /// in its [`Placement`]. Draws only black when no frame was uploaded yet.
    pub fn render(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        target_format: wgpu::TextureFormat,
        target_size: (u32, u32),
    ) {
        if !self.present_pipelines.contains_key(&target_format) {
            let pipeline = make_pipeline(
                &self.device,
                &self.module,
                &self.present_layout,
                "fs_present",
                target_format,
            );
            self.present_pipelines.insert(target_format, pipeline);
        }
        let placement = self.placement(target_size);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("lumen-render present"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        let (Some(planes), Some(p)) = (self.planes.as_ref(), placement) else {
            return;
        };
        if p.width == 0 || p.height == 0 {
            return;
        }
        let params = PresentParams {
            flags: [p.rotation.index(), u32::from(target_format.is_srgb()), 0, 0],
            crop: [p.crop.x, p.crop.y, p.crop.width, p.crop.height],
        };
        // A buffer per draw, so two renders recorded before one submit keep their own settings.
        let params = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("lumen-render present params"),
                contents: bytemuck::bytes_of(&params),
                usage: wgpu::BufferUsages::UNIFORM,
            });
        let sampler = match p.filter {
            Filter::Nearest => &self.nearest,
            Filter::Linear => &self.linear,
        };
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("lumen-render present"),
            layout: &self.present_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&planes.picture_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        });
        pass.set_pipeline(&self.present_pipelines[&target_format]);
        pass.set_bind_group(0, &group, &[]);
        pass.set_viewport(
            p.x as f32,
            p.y as f32,
            p.width as f32,
            p.height as f32,
            0.0,
            1.0,
        );
        pass.draw(0..3, 0..1);
    }

    /// The converted RGB picture of the last frame (Rgba16Float, frame size), if any.
    pub fn picture(&self) -> Option<&wgpu::Texture> {
        self.planes.as_ref().map(|p| &p.picture)
    }

    fn make_planes(&self, width: u32, height: u32, layout: PixelLayout) -> Planes {
        let format = |comps: u32| match (layout.bytes_per_sample(), comps) {
            (1, 1) => wgpu::TextureFormat::R8Uint,
            (1, _) => wgpu::TextureFormat::Rg8Uint,
            (_, 1) => wgpu::TextureFormat::R16Uint,
            (_, _) => wgpu::TextureFormat::Rg16Uint,
        };
        let textures: Vec<wgpu::Texture> = (0..layout.plane_count())
            .map(|i| {
                let (w, h, comps) = layout.plane_size(i, width, height);
                self.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("lumen-render plane"),
                    size: wgpu::Extent3d {
                        width: w,
                        height: h,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: format(comps),
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                })
            })
            .collect();
        let views: Vec<wgpu::TextureView> = textures
            .iter()
            .map(|t| t.create_view(&Default::default()))
            .collect();
        // NV12/P010 have one interleaved chroma plane: bind it in both chroma slots.
        let c2 = views.get(2).unwrap_or(&views[1]);
        let convert_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("lumen-render convert"),
            layout: &self.convert_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.convert_params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&views[0]),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&views[1]),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(c2),
                },
            ],
        });
        let picture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("lumen-render picture"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: PICTURE_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let picture_view = picture.create_view(&Default::default());
        Planes {
            width,
            height,
            layout,
            textures,
            picture,
            picture_view,
            convert_group,
        }
    }
}

fn make_pipeline(
    device: &wgpu::Device,
    module: &wgpu::ShaderModule,
    layout: &wgpu::BindGroupLayout,
    fragment: &str,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("lumen-render"),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(fragment),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_full"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(fragment),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}
