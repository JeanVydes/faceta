//! Colors, borders, and the resolved visual style of one box.

use super::{Insets, Length};

/// A straight color in non-premultiplied sRGB with an alpha channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Color {
    red: u8,
    green: u8,
    blue: u8,
    alpha: u8,
}

impl Color {
    /// Fully transparent black.
    pub const TRANSPARENT: Self = Self::rgba(0, 0, 0, 0);
    /// Opaque black.
    pub const BLACK: Self = Self::rgb(0, 0, 0);
    /// Opaque white.
    pub const WHITE: Self = Self::rgb(255, 255, 255);

    /// Creates an opaque color from sRGB channels.
    pub const fn rgb(red: u8, green: u8, blue: u8) -> Self {
        Self::rgba(red, green, blue, u8::MAX)
    }

    /// Creates a color from sRGB channels and alpha.
    pub const fn rgba(red: u8, green: u8, blue: u8, alpha: u8) -> Self {
        Self {
            red,
            green,
            blue,
            alpha,
        }
    }

    /// Returns the red channel.
    pub const fn red(self) -> u8 {
        self.red
    }

    /// Returns the green channel.
    pub const fn green(self) -> u8 {
        self.green
    }

    /// Returns the blue channel.
    pub const fn blue(self) -> u8 {
        self.blue
    }

    /// Returns the alpha channel.
    pub const fn alpha(self) -> u8 {
        self.alpha
    }
}

impl Default for Color {
    fn default() -> Self {
        Self::TRANSPARENT
    }
}

/// How a border line is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BorderStyle {
    /// An unbroken line.
    #[default]
    Solid,
    /// Long dashes.
    Dashed,
    /// Round dots.
    Dotted,
    /// Two thin lines.
    Double,
}

/// A stroked outline around a box.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Border {
    /// Stroke thickness on each side.
    pub width: Insets<Length>,
    /// Stroke color.
    pub color: Color,
    /// Pattern of the stroke.
    pub style: BorderStyle,
}

impl Border {
    /// Creates a uniform solid border.
    pub const fn all(width: Length, color: Color) -> Self {
        Self {
            width: Insets::all(width),
            color,
            style: BorderStyle::Solid,
        }
    }

    /// Creates a uniform border with an explicit style.
    pub const fn styled(width: Length, color: Color, style: BorderStyle) -> Self {
        Self {
            width: Insets::all(width),
            color,
            style,
        }
    }
}

/// The visual description of one box, independent of its content.
///
/// Layout intent is not part of this type. A node carries both: a layout
/// style decides where the box goes and this style decides how it looks.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Style {
    /// Fill painted behind the box content.
    pub background: Option<Color>,
    /// Outline painted around the box.
    pub border: Option<Border>,
    /// Corner rounding applied to the background and border.
    pub corner_radius: Insets<Length>,
    /// Layer opacity in the inclusive range `0.0..=1.0`.
    pub opacity: f32,
    /// Typography for text inside the box, or inherited when absent.
    pub text: Option<super::TextStyle>,
}

impl Style {
    /// Creates an empty style with full opacity.
    pub fn new() -> Self {
        Self {
            opacity: 1.0,
            ..Self::default()
        }
    }

    /// Sets the typography of text inside the box.
    pub fn text(mut self, text: super::TextStyle) -> Self {
        self.text = Some(text);
        self
    }

    /// Sets the background fill.
    pub fn background(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }

    /// Sets the outline.
    pub fn border(mut self, border: Border) -> Self {
        self.border = Some(border);
        self
    }

    /// Sets uniform corner rounding.
    pub fn rounded(mut self, radius: Length) -> Self {
        self.corner_radius = Insets::all(radius);
        self
    }

    /// Sets the layer opacity.
    ///
    /// # Errors
    ///
    /// Rejects values outside `0.0..=1.0` or NaN.
    pub fn opacity(mut self, opacity: f32) -> Result<Self, OpacityError> {
        if opacity.is_finite() && (0.0..=1.0).contains(&opacity) {
            self.opacity = opacity;
            Ok(self)
        } else {
            Err(OpacityError)
        }
    }
}

/// An opacity could not be represented.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpacityError;

impl std::fmt::Display for OpacityError {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        output.write_str("opacity must be finite and within 0.0..=1.0")
    }
}

impl std::error::Error for OpacityError {}
