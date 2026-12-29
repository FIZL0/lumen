//! wgpu presenter for decoded frames, YUV 4:2:0 and 4:4:4.
//!
//! [`Presenter`] uploads a [`YuvFrame`] (NV12, P010 or planar I420 / I420P10 for 4:2:0, planar 8 or
//! 10 bit for 4:4:4),
//! converts it to RGB in a shader with the frame's colour matrix and range, and draws it into any
//! target view: 1:1 when the picture matches the target, fitted and letterboxed otherwise, optionally
//! rotated. The window and surface belong to the caller.

pub mod color;
pub mod frame;
pub mod placement;
mod presenter;
pub mod slide;

pub use color::{ColorMatrix, ColorRange, ConversionMatrix, yuv_to_rgb};
pub use frame::{FrameError, PixelLayout, Plane, YuvFrame};
pub use placement::{ClearPart, Crop, Filter, MAX_ZOOM, Placement, Rotation, ScalingMode, Zoom};
pub use presenter::Presenter;
pub use slide::Slide;
