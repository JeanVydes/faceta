//! Public facade for Faceta's portable UI, presenters, and control API.

pub use faceta_core as core;
pub use faceta_layout as layout;

pub use faceta_style as style;

#[cfg(feature = "desktop")]
pub use faceta_desktop as desktop;
#[cfg(feature = "headless")]
pub use faceta_headless as headless;
#[cfg(feature = "inspect")]
pub use faceta_inspect as inspect;
#[cfg(feature = "terminal")]
pub use faceta_terminal as terminal;
