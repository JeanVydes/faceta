//! Developer-defined semantic paths.

use std::{error::Error, fmt, str::FromStr, sync::Arc};

/// A node's key within the children of its parent.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeKey(Arc<str>);

impl FromStr for NodeKey {
    type Err = PathError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        if valid_segment(value) {
            Ok(Self(value.into()))
        } else {
            Err(PathError)
        }
    }
}

impl NodeKey {
    /// Creates a key from a validated static segment.
    ///
    /// The segment is trusted and not revalidated, so callers should use this
    /// only for literals they control.
    pub fn from_static(value: &'static str) -> Self {
        Self(value.into())
    }
}

fn valid_segment(segment: &str) -> bool {
    !matches!(segment, "" | "." | "..")
        && !segment
            .chars()
            .any(|ch| ch == '/' || ch.is_control() || ch.is_whitespace())
}

/// A canonical semantic path such as `/editor/save`.
///
/// Paths start with a slash and contain nonempty segments without whitespace
/// or control characters. The segments `.` and `..` are reserved.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SemanticPath(Arc<str>);

impl SemanticPath {
    /// The root path, which selects no node on its own.
    pub fn empty() -> Self {
        Self("/".into())
    }

    pub(crate) fn for_child(parent: Option<&Self>, key: &NodeKey) -> Self {
        let prefix = parent.map_or("", Self::as_str);
        Self(format!("{prefix}/{}", key.0).into())
    }

    /// Returns the validated path as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for SemanticPath {
    type Err = PathError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let path = value.strip_prefix('/').ok_or(PathError)?;
        if !path.split('/').all(valid_segment) {
            return Err(PathError);
        }

        Ok(Self(value.into()))
    }
}

impl fmt::Display for SemanticPath {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str(self.as_str())
    }
}

/// A path did not conform to the canonical semantic path grammar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PathError;

impl fmt::Display for PathError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str("invalid semantic path")
    }
}

impl Error for PathError {}
