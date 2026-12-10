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

    /// Returns the color with a different alpha.
    pub const fn with_alpha(self, alpha: u8) -> Self {
        Self { alpha, ..self }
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

/// A drop or inset shadow, mirroring CSS `box-shadow`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    /// Horizontal offset, positive to the right.
    pub x: Length,
    /// Vertical offset, positive downward.
    pub y: Length,
    /// Blur radius.
    pub blur: Length,
    /// Spread: grows the shadow before blurring.
    pub spread: Length,
    /// Shadow color, usually translucent.
    pub color: Color,
    /// Whether the shadow is drawn inside the box.
    pub inset: bool,
}

impl Shadow {
    /// Creates a soft outer shadow with the standard 24-unit blur.
    pub const fn soft(y: Length, color: Color) -> Self {
        Self {
            x: Length::ZERO,
            y,
            blur: Length::units(24),
            spread: Length::ZERO,
            color,
            inset: false,
        }
    }

    /// Creates a crisp offset shadow.
    pub const fn hard(x: Length, y: Length, color: Color) -> Self {
        Self {
            x,
            y,
            blur: Length::ZERO,
            spread: Length::ZERO,
            color,
            inset: false,
        }
    }

    /// Sets the blur radius.
    pub const fn with_blur(mut self, blur: Length) -> Self {
        self.blur = blur;
        self
    }

    /// Sets the spread.
    pub const fn with_spread(mut self, spread: Length) -> Self {
        self.spread = spread;
        self
    }

    /// Draws the shadow inside the box.
    pub const fn inset(mut self) -> Self {
        self.inset = true;
        self
    }
}

/// Evenly spaces stops for a list of colors.
fn even(colors: &[Color]) -> Vec<Stop> {
    let last = colors.len().saturating_sub(1).max(1) as f32;
    colors
        .iter()
        .enumerate()
        .map(|(index, color)| Stop {
            at: index as f32 / last,
            color: *color,
        })
        .collect()
}

/// A color stop in a gradient.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stop {
    /// Position along the gradient in `0.0..=1.0`.
    pub at: f32,
    /// Color at that position.
    pub color: Color,
}

/// Where a gradient starts and ends.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum GradientKind {
    /// Along a line at an angle in degrees: `0` points right, `90` down.
    Linear {
        /// Angle in degrees, any value in a full turn.
        angle: f32,
    },
    /// From the center outward.
    Radial {
        /// Horizontal center as a fraction of the box.
        cx: f32,
        /// Vertical center as a fraction of the box.
        cy: f32,
        /// Radius as a fraction of the shorter side.
        radius: f32,
    },
    /// Around the center, starting at twelve o'clock.
    Conic {
        /// Horizontal center as a fraction of the box.
        cx: f32,
        /// Vertical center as a fraction of the box.
        cy: f32,
        /// Angle in degrees where the sweep starts.
        angle: f32,
    },
}

/// A gradient fill with any number of stops.
#[derive(Clone, Debug, PartialEq)]
pub struct Gradient {
    /// Shape and direction of the gradient.
    pub kind: GradientKind,
    /// Stops in ascending order.
    pub stops: Vec<Stop>,
    /// Whether the last color repeats beyond the end.
    pub repeating: bool,
}

impl Gradient {
    /// A linear gradient at an angle.
    pub fn linear(angle: f32, stops: Vec<Stop>) -> Self {
        Self {
            kind: GradientKind::Linear { angle },
            stops,
            repeating: false,
        }
    }

    /// A radial gradient centered in the box.
    pub fn radial(cx: f32, cy: f32, radius: f32, stops: Vec<Stop>) -> Self {
        Self {
            kind: GradientKind::Radial { cx, cy, radius },
            stops,
            repeating: false,
        }
    }

    /// A conic gradient around the box center.
    pub fn conic(angle: f32, stops: Vec<Stop>) -> Self {
        Self {
            kind: GradientKind::Conic {
                cx: 0.5,
                cy: 0.5,
                angle,
            },
            stops,
            repeating: false,
        }
    }

    /// Builds a linear gradient from evenly spaced colors.
    pub fn from_colors(angle: f32, colors: &[Color]) -> Self {
        Self::linear(angle, even(colors))
    }

    /// Repeats the stop pattern beyond its ends.
    pub fn repeating(mut self) -> Self {
        self.repeating = true;
        self
    }

    /// Resolves the color at a position along the gradient.
    pub fn color_at(&self, t: f32) -> Option<Color> {
        let t = t.clamp(0.0, 1.0);
        let mut previous = self.stops.first()?;
        if t <= previous.at {
            return Some(previous.color);
        }
        for next in &self.stops {
            if t <= next.at {
                let span = (next.at - previous.at).max(f32::EPSILON);
                return Some(super::Lerp::lerp(
                    previous.color,
                    next.color,
                    (t - previous.at) / span,
                ));
            }
            previous = next;
        }
        Some(previous.color)
    }
}

/// Clipping and overflow behavior of a box.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Overflow {
    /// Children may paint outside the box.
    #[default]
    Visible,
    /// Children are clipped to the box, and the box may scroll.
    Hidden,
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

    /// Creates a solid border that strokes only the given sides.
    ///
    /// This covers the CSS one-sided rules, such as `border-top` under a
    /// footer row or `border-right` on a sidebar.
    pub const fn sides(width: Insets<Length>, color: Color) -> Self {
        Self {
            width,
            color,
            style: BorderStyle::Solid,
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
    /// Shadows painted behind the box, outermost first.
    ///
    /// CSS allows a comma-separated list, so several shadows can stack.
    pub shadows: Vec<Shadow>,
    /// Gradient fill painted instead of `background`.
    pub gradient: Option<Gradient>,
    /// Whether children are clipped.
    pub overflow: Overflow,
}

impl Style {
    /// Creates an empty style with full opacity.
    pub fn new() -> Self {
        Self {
            opacity: 1.0,
            ..Self::default()
        }
    }

    /// Adds a shadow behind the box.
    pub fn shadow(mut self, shadow: Shadow) -> Self {
        self.shadows.push(shadow);
        self
    }

    /// Sets a gradient fill.
    pub fn gradient(mut self, gradient: Gradient) -> Self {
        self.gradient = Some(gradient);
        self
    }

    /// Clips children to this box.
    pub fn overflow_hidden(mut self) -> Self {
        self.overflow = Overflow::Hidden;
        self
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
