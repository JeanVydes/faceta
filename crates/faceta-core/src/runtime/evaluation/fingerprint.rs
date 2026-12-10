//! Deterministic fingerprints of watched state projections.
//!
//! A fingerprint answers "did this value change?", not "is this value equal?".
//! Two different values can share a fingerprint; the consequence is a memo
//! that is reused although a dependency changed, never a wrong comparison of
//! values that differ in every bit. Applications that need exactness
//! fingerprint a value that is already unique, or pass an exact digest in
//! [`Hashed`].

use std::{
    fmt,
    hash::{Hash, Hasher},
};

/// A value that can tell whether a watched projection changed.
///
/// Implementations feed a deterministic representation of the value into
/// `state`. The representation must be stable across turns of one runtime,
/// because the memo store compares a fingerprint recorded on an earlier pass
/// with one computed now.
pub trait Fingerprint {
    /// Feeds a deterministic representation of this value into `state`.
    fn fingerprint(&self, state: &mut Fnv);
}

/// Fingerprints a value without a context.
pub fn fingerprint(value: &impl Fingerprint) -> Fingerprinted {
    let mut state = Fnv::new();
    value.fingerprint(&mut state);
    Fingerprinted(state.finish())
}

/// A value whose fingerprint the application already computed.
///
/// The wrapped number is used verbatim, so the application owns both the
/// digest and its collision behavior.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Hashed(pub u64);

impl Fingerprint for Hashed {
    fn fingerprint(&self, state: &mut Fnv) {
        state.write_u64(self.0);
    }
}

/// The 64-bit result of fingerprinting one value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Fingerprinted(u64);

impl Fingerprinted {
    /// Returns the numeric fingerprint.
    pub const fn get(self) -> u64 {
        self.0
    }
}

impl fmt::Display for Fingerprinted {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(output, "{:#018x}", self.0)
    }
}

/// FNV-1a, a small deterministic hasher used for fingerprints.
///
/// The standard library's `RandomState` is deliberately not used: its seed is
/// chosen per process, and a fingerprint must compare equal to one recorded by
/// the same runtime on an earlier turn.
#[derive(Clone, Debug)]
pub struct Fnv {
    hash: u64,
}

impl Fnv {
    /// The FNV-1a offset basis.
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    /// The FNV-1a prime.
    const PRIME: u64 = 0x0000_0100_0000_01b3;

    /// Starts a new fingerprint.
    pub const fn new() -> Self {
        Self { hash: Self::OFFSET }
    }

    fn write_u8(&mut self, byte: u8) {
        self.hash ^= u64::from(byte);
        self.hash = self.hash.wrapping_mul(Self::PRIME);
    }

    fn write_usize(&mut self, value: usize) {
        self.write(&value.to_le_bytes());
    }

    fn write_u32(&mut self, value: u32) {
        self.write(&value.to_le_bytes());
    }

    fn write_u64(&mut self, value: u64) {
        self.write(&value.to_le_bytes());
    }
}

impl Default for Fnv {
    fn default() -> Self {
        Self::new()
    }
}

impl Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.hash
    }

    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.write_u8(*byte);
        }
    }
}

impl<T: Fingerprint + ?Sized> Fingerprint for &T {
    fn fingerprint(&self, state: &mut Fnv) {
        (**self).fingerprint(state);
    }
}

impl Fingerprint for str {
    fn fingerprint(&self, state: &mut Fnv) {
        // The length keeps concatenations apart: "ab" + "c" differs from "a" + "bc".
        state.write_usize(self.len());
        state.write(self.as_bytes());
    }
}

impl Fingerprint for String {
    fn fingerprint(&self, state: &mut Fnv) {
        self.as_str().fingerprint(state);
    }
}

impl Fingerprint for bool {
    fn fingerprint(&self, state: &mut Fnv) {
        state.write_u8(u8::from(*self));
    }
}

impl Fingerprint for char {
    fn fingerprint(&self, state: &mut Fnv) {
        state.write_u32(u32::from(*self));
    }
}

macro_rules! integer_fingerprints {
    ($($type:ty),* $(,)?) => {
        $(
            impl Fingerprint for $type {
                fn fingerprint(&self, state: &mut Fnv) {
                    state.write(&self.to_le_bytes());
                }
            }
        )*
    };
}

integer_fingerprints!(u8, u16, u32, u64, usize, i8, i16, i32, i64, isize);

impl<T: Fingerprint> Fingerprint for Option<T> {
    fn fingerprint(&self, state: &mut Fnv) {
        match self {
            None => state.write_u8(0),
            Some(value) => {
                state.write_u8(1);
                value.fingerprint(state);
            }
        }
    }
}

impl<T: Fingerprint> Fingerprint for [T] {
    fn fingerprint(&self, state: &mut Fnv) {
        state.write_usize(self.len());
        for value in self {
            value.fingerprint(state);
        }
    }
}

impl<T: Fingerprint> Fingerprint for Vec<T> {
    fn fingerprint(&self, state: &mut Fnv) {
        self.as_slice().fingerprint(state);
    }
}
