//! GPU rendering contracts for Faceta: paint lists, damage, and captures.
//!
//! [`paint_boxes`] and [`damage`] are pure and portable. The optional `gpu`
//! feature adds an offscreen Vello renderer that needs no window.

mod paint;

#[cfg(feature = "gpu")]
mod gpu;

pub use paint::{Capture, Painted, damage, paint_boxes};

#[cfg(feature = "gpu")]
pub use gpu::{GpuRenderer, RenderError, pixels};
