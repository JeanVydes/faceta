//! Named icon lookup over application-provided definitions.

use std::collections::BTreeMap;

use faceta_style::Color;

use super::path::Path;

/// How an icon is drawn.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Source {
    /// A vector path stroked or filled.
    Vector(Path),
    /// A glyph from a font, identified by its code point.
    Glyph {
        /// Font family name.
        family: String,
        /// Unicode scalar drawn as the icon.
        character: char,
    },
}

/// One icon definition.
#[derive(Clone, Debug, PartialEq)]
pub struct Icon {
    /// Stable name used for lookup, such as `"chevron-right"`.
    pub name: String,
    /// Geometry or glyph.
    pub source: Source,
    /// Default tint, or the text color when absent.
    pub color: Option<Color>,
    /// Whether the path is filled instead of stroked.
    pub filled: bool,
}

/// A collection of icons registered by an application.
#[derive(Clone, Debug, Default)]
pub struct IconSet {
    icons: BTreeMap<String, Icon>,
}

impl IconSet {
    /// Creates an empty set with no built-in icons.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers an icon, replacing one with the same name.
    pub fn insert(&mut self, icon: Icon) {
        self.icons.insert(icon.name.clone(), icon);
    }

    /// Looks an icon up by name.
    pub fn get(&self, name: &str) -> Option<&Icon> {
        self.icons.get(name)
    }

    /// Returns every registered icon name in sorted order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.icons.keys().map(String::as_str)
    }

    /// Resolves an icon's geometry, returning an error when it is unknown.
    ///
    /// # Errors
    ///
    /// Returns [`IconError::Unknown`] for a name that was never registered.
    pub fn resolve(&self, name: &str) -> Result<&Icon, IconError> {
        self.get(name)
            .ok_or_else(|| IconError::Unknown(name.to_owned()))
    }

    /// Returns how many icons are registered.
    pub fn len(&self) -> usize {
        self.icons.len()
    }

    /// Reports whether no icon is registered.
    pub fn is_empty(&self) -> bool {
        self.icons.is_empty()
    }
}

/// An icon could not be resolved.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum IconError {
    /// No icon with that name was registered.
    #[error("unknown icon {0:?}")]
    Unknown(String),
}
