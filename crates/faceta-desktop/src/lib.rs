//! Desktop window host, input normalization, and native integration for Faceta.
//!
//! The winit event loop lives in [`presenter`], the portable input vocabulary
//! in [`input`], and the surface state machine in [`surface`]. Handlers own
//! the Faceta runtime, so no platform callback mutates application state.

mod input;
mod layout;
mod presenter;
mod surface;
mod text;

pub use input::{Direction, InputEvent, Key, Modifiers, Pointer, normalize};
pub use layout::{MeasureError, layout, origin};
pub use presenter::{Desktop, DesktopConfig, DesktopError, DesktopHandler, run};
pub use surface::{SurfaceError, SurfaceEvent, SurfaceLifecycle};
pub use text::{Line, TextError, TextLayout, shape};
