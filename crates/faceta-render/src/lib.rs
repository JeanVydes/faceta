//! GPU rendering contracts for Faceta: paint lists, damage, caches, and captures.
//!
//! [`paint_boxes`] and [`damage`] are pure and portable. The optional `gpu`
//! feature adds an offscreen Vello renderer that needs no window.

mod cache;
mod compositor;
mod fragment;
mod paint;

#[cfg(feature = "gpu")]
mod gpu;

pub use cache::{Cache, CacheStats};
pub use compositor::{Frame, FrameWork, compose, compose_with_origin, full};
pub use fragment::{FragmentKey, FragmentPass, FragmentWork, retain};
pub use paint::{Capture, Image, Painted, Shape, TextRun, cull, damage, paint_boxes};

#[cfg(feature = "gpu")]
pub use gpu::{
    FrameScene, FrameTiming, GpuRenderer, RenderError, compose_frame, draw_shape, draw_text,
    pixels, present_format, scene,
};
