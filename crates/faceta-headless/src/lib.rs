//! A deterministic host and semantic observation probe for Faceta.

mod host;
mod probe;

pub use host::{ClockOverflow, Headless};
pub use probe::{Probe, ProbeError};
