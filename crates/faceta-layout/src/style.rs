//! Declarative container and item layout properties.
//!
//! Layout intent is separate from visual style. These types decide how a box
//! and its children are placed; they never describe color or appearance.

use std::num::NonZeroU16;

use faceta_style::{Align, Axis, Insets, Length, Size};

/// A preferred, minimum or maximum box dimension.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Dimension {
    /// Let the solver choose the dimension.
    #[default]
    Auto,
    /// Use the given logical length.
    Length(Length),
    /// Use the full corresponding containing dimension.
    Fill,
}

/// How a positioned box is taken out of the normal flow.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Position {
    /// Place the box in its parent's flow.
    #[default]
    Relative,
    /// Place the box against its parent's box using [`LayoutStyle::inset`].
    ///
    /// Overlays, panels, and floating pieces are compositions of this mode,
    /// not separate components.
    Absolute,
}

/// Distribution of unused space along the main flex axis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Distribution {
    /// Pack items at the leading edge.
    #[default]
    Start,
    /// Center the group.
    Center,
    /// Pack items at the trailing edge.
    End,
    /// Distribute unused space between items.
    SpaceBetween,
}

/// A one-axis flow with optional wrapping.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Flex {
    /// Main direction.
    pub axis: Axis,
    /// Whether items can continue on another line.
    pub wrap: bool,
    /// Cross-axis item alignment.
    pub align: Align,
    /// Main-axis space distribution.
    pub distribute: Distribution,
}

/// A single grid track.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Track {
    /// Size the track from its contents.
    Auto,
    /// Give the track a fixed logical length.
    Length(Length),
    /// Assign a positive share of the available flexible space.
    Fraction(NonZeroU16),
}

/// A grid with explicit tracks and row-major automatic placement.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Grid {
    /// Explicit column tracks.
    pub columns: Vec<Track>,
    /// Explicit row tracks. Additional rows size from their contents.
    pub rows: Vec<Track>,
}

/// How a node distributes its children.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Flow {
    /// Use a flex container.
    Flex(Flex),
    /// Use a grid container.
    Grid(Grid),
}

impl Default for Flow {
    fn default() -> Self {
        Self::Flex(Flex::default())
    }
}

/// Layout properties of a node, independent of its appearance or semantics.
#[derive(Clone, Debug, PartialEq)]
pub struct LayoutStyle {
    /// Layout algorithm for child nodes.
    pub flow: Flow,
    /// Preferred border-box size.
    pub size: Size<Dimension>,
    /// Minimum border-box size.
    pub min_size: Size<Dimension>,
    /// Maximum border-box size.
    pub max_size: Size<Dimension>,
    /// Space between the border box and its content.
    pub padding: Insets<Length>,
    /// Space outside the border box.
    pub margin: Insets<Length>,
    /// Horizontal and vertical separation between items or tracks.
    pub gap: Size<Length>,
    /// Relative weight for distributing positive free space in a flex parent.
    pub grow: u16,
    /// Relative weight for shrinking in a flex parent.
    pub shrink: u16,
    /// Alignment of this box on its parent's cross axis.
    pub align_self: Option<Align>,
    /// Whether this box participates in its parent's flow.
    pub position: Position,
    /// Offsets from the edges of the containing box for absolute placement.
    pub inset: Insets<Option<Length>>,
    /// Scroll offset applied to this box's children, in logical units.
    ///
    /// Positive values move the content up and left, as a wheel scroll does.
    pub scroll: Size<f32>,
    /// Whether children are clipped to this box's padding box.
    ///
    /// A scrolling container sets this so its content cannot paint outside.
    pub clips: bool,
}

impl Default for LayoutStyle {
    fn default() -> Self {
        Self {
            flow: Flow::default(),
            size: Size::default(),
            min_size: Size::default(),
            max_size: Size::default(),
            padding: Insets::default(),
            margin: Insets::default(),
            gap: Size::default(),
            grow: 0,
            shrink: 1,
            align_self: None,
            position: Position::default(),
            inset: Insets::default(),
            scroll: Size::new(0.0, 0.0),
            clips: false,
        }
    }
}

impl LayoutStyle {
    /// Creates a flex container along one axis.
    pub fn flex(axis: Axis) -> Self {
        Self {
            flow: Flow::Flex(Flex {
                axis,
                ..Flex::default()
            }),
            ..Self::default()
        }
    }

    /// Creates a grid container with explicit tracks.
    pub fn grid(grid: Grid) -> Self {
        Self {
            flow: Flow::Grid(grid),
            ..Self::default()
        }
    }

    /// Sets padding on every side.
    pub fn padding(mut self, padding: Length) -> Self {
        self.padding = Insets::all(padding);
        self
    }

    /// Sets independent padding on each side.
    pub fn padding_sides(mut self, padding: Insets<Length>) -> Self {
        self.padding = padding;
        self
    }

    /// Sets the gap between children.
    pub fn gap(mut self, gap: Length) -> Self {
        self.gap = Size::new(gap, gap);
        self
    }

    /// Sets the preferred size.
    pub fn size(mut self, size: Size<Dimension>) -> Self {
        self.size = size;
        self
    }

    /// Sets the minimum size the solver may not shrink below.
    pub fn min_size(mut self, min: Size<Dimension>) -> Self {
        self.min_size = min;
        self
    }

    /// Sets the maximum size the solver may not grow past.
    pub fn max_size(mut self, max: Size<Dimension>) -> Self {
        self.max_size = max;
        self
    }

    /// Sets the share of leftover space this box takes along the main axis.
    ///
    /// Zero keeps the box at its content size; a positive weight grows it.
    pub fn grow(mut self, weight: u16) -> Self {
        self.grow = weight;
        self
    }

    /// Sets how readily the box shrinks when space is short.
    pub fn shrink(mut self, weight: u16) -> Self {
        self.shrink = weight;
        self
    }

    /// Takes the box out of flow and pins it to the given edges.
    pub fn absolute(mut self, inset: Insets<Option<Length>>) -> Self {
        self.position = Position::Absolute;
        self.inset = inset;
        self
    }

    /// Stacks children in rows that share the container's height.
    ///
    /// Each child lands in one equal row track, so content never overlaps and
    /// the rows fill the container instead of collapsing to their text.
    pub fn rows(count: usize) -> Self {
        let grid = Grid {
            rows: std::iter::repeat_n(
                Track::Fraction(NonZeroU16::new(1).unwrap_or(NonZeroU16::MIN)),
                count,
            )
            .collect(),
            ..Grid::default()
        };
        Self {
            flow: Flow::Grid(grid),
            ..Self::default()
        }
    }

    /// Stacks children in content-sized rows without stretching them.
    ///
    /// Unlike [`LayoutStyle::auto_rows`], items keep their own height and
    /// align to the start of their row.
    pub fn stack(count: usize) -> Self {
        let grid = Grid {
            rows: std::iter::repeat_n(Track::Auto, count).collect(),
            ..Grid::default()
        };
        Self {
            flow: Flow::Grid(grid),
            ..Self::default()
        }
    }

    /// Stacks children in rows sized from their content.
    ///
    /// Use this when each row should be as tall as its text needs.
    pub fn auto_rows(count: usize) -> Self {
        let grid = Grid {
            rows: std::iter::repeat_n(Track::Auto, count).collect(),
            ..Grid::default()
        };
        Self {
            flow: Flow::Grid(grid),
            ..Self::default()
        }
    }

    /// Makes this box a scrolling viewport at an offset.
    ///
    /// Children are translated by `offset` and clipped to the box.
    pub fn scrolling(mut self, offset: Size<f32>) -> Self {
        self.scroll = offset;
        self.clips = true;
        self
    }

    /// Sets this box's cross-axis alignment within its parent line.
    pub fn align_self(mut self, align: Align) -> Self {
        self.align_self = Some(align);
        self
    }
}
