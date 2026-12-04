//! A deterministic host and semantic observation probe for Faceta.

mod host;
mod probe;

pub use host::{ClockOverflow, Executor, Headless};
pub use probe::{Probe, ProbeError};
