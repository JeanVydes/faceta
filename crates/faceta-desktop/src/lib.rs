//! Desktop window host, input normalization, and native integration for Faceta.
//!
//! The winit event loop is owned by [`run`], the portable input vocabulary by
//! [`InputEvent`], and the surface state machine by [`SurfaceLifecycle`].
//! Handlers own the Faceta runtime, so no platform callback mutates
//! application state.

mod accessibility;
#[cfg(feature = "gpu")]
mod caret_paint;
mod dispatch;
mod fonts;
mod frame;
mod ime;
mod input;
mod invalidation;
mod layout;
mod overlay;
mod presenter;
mod router;
mod scroll;
mod surface;
mod text;
#[cfg(feature = "gpu")]
mod text_runs;

pub use accessibility::{Element, focused_tree, project, tree_update, tree_update_with};
#[cfg(feature = "gpu")]
pub use caret_paint::paint_caret;
pub use dispatch::{Dispatch, EditIntent, Intent, Source, from_input, tab};
pub use faceta_core::input::hit_areas as core_hit_areas;
pub use faceta_layout::{ScrollNode, SolveWork, Synced};
#[cfg(feature = "gpu")]
pub use faceta_render;
pub use frame::{Clock, FrameCache, FrameLayout, hit_areas, interactions};
pub use ime::Composition;
pub use input::{Direction, InputEvent, Key, Modifiers, Pointer, normalize};
pub use invalidation::{LayoutCache, LayoutWork};
pub use layout::{MeasureError, layout, origin, scroll};
pub use overlay::{Overlay, OverlayKind, Overlays, PressOutcome};
pub use presenter::{
    AccessibilityRequest, Desktop, DesktopConfig, DesktopError, DesktopHandler, run,
};
pub use router::{Emitted, HitArea, Router, extent, topmost};
pub use scroll::ScrollBar;
pub use surface::{SurfaceError, SurfaceEvent, SurfaceLifecycle};
pub use text::CaretRect as ImeArea;
pub use text::{
    CaretRect, Line, ShapedGlyph, TextError, TextLayout, caret, color_brush, shape, shape_rich,
};
#[cfg(feature = "gpu")]
pub use text_runs::TextRuns;
pub use winit;
