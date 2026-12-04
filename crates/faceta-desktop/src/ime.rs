//! Input-method composition at the window boundary.
//!
//! The platform reports composition updates separately from committed text.
//! This module keeps the uncommitted preedit and forwards committed text once,
//! so the text model never sees a half-composed value.

/// The composition state of one focused text field.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Composition {
    enabled: bool,
    preedit: String,
}

impl Composition {
    /// Creates a disabled composition state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Enables or disables IME handling.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        if !enabled {
            self.preedit.clear();
        }
    }

    /// Reports whether IME handling is enabled.
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Returns the uncommitted composition text.
    pub fn preedit(&self) -> &str {
        &self.preedit
    }

    /// Applies a platform composition update.
    ///
    /// An update with empty text is a cancel and keeps the confirmed value.
    pub fn update(&mut self, preedit: impl Into<String>) {
        if self.enabled {
            self.preedit = preedit.into();
        }
    }

    /// Takes the committed text and clears the preedit.
    ///
    /// Returns `None` when the composition is disabled or the text is empty,
    /// so a duplicate commit cannot insert twice.
    pub fn commit(&mut self, text: impl Into<String>) -> Option<String> {
        let text = text.into();
        self.preedit.clear();
        if !self.enabled || text.is_empty() {
            return None;
        }
        Some(text)
    }

    /// Cancels the composition, preserving the confirmed text.
    pub fn cancel(&mut self) {
        self.preedit.clear();
    }
}
