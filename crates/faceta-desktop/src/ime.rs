//! Input-method composition at the window boundary.
//!
//! The platform reports composition updates separately from committed text.
//! This module keeps the uncommitted preedit, computes the geometry the
//! platform needs to place its candidate window, and forwards committed text
//! once so the text model never sees a half-composed value.

use faceta_style::{Length, TextStyle};

use super::text::{CaretRect, TextError, caret};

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

    /// Computes where the platform should place its candidate window.
    ///
    /// The area spans the preedit when it is active, and the caret otherwise.
    /// Coordinates are relative to the text box, so a presenter adds the
    /// box origin.
    ///
    /// # Errors
    ///
    /// Propagates a text error from shaping.
    pub fn geometry(
        &self,
        confirmed: &str,
        caret_offset: usize,
        style: &TextStyle,
        max_width: Length,
    ) -> Result<CaretRect, TextError> {
        let start = caret_offset.min(confirmed.len());
        let caret_rect = caret(confirmed, style, max_width, start)?;
        if self.preedit.is_empty() {
            return Ok(caret_rect);
        }
        let end = start
            .saturating_add(self.preedit.len())
            .min(confirmed.len());
        let preedit_end = caret(confirmed, style, max_width, end)?;
        let x = caret_rect.x.min(preedit_end.x);
        let right = (caret_rect.x + caret_rect.width).max(preedit_end.x + preedit_end.width);
        Ok(CaretRect {
            x,
            y: caret_rect.y,
            width: right - x,
            height: caret_rect.height,
        })
    }
}
