//! Shared helpers for the evaluation tests.

use std::error::Error;

/// Result type for tests that can fail while building fixtures.
pub(super) type TestResult<T = ()> = Result<T, Box<dyn Error>>;
