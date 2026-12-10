//! Portable layout solving with no renderer, fonts, or native windows.

mod scroll;
mod style;
mod tree;

use taffy::prelude::AvailableSpace;

use super::{Available, LayoutItem, LayoutResult, Length, Measure, Size};

pub use scroll::{ScrollNode, apply_scroll};
pub use tree::{LayoutTree, SolveWork, Synced};

/// The deepest node chain the solver accepts.
pub(super) const MAX_DEPTH: usize = 128;

/// Solves flex and grid layout over ordered nodes with application measurements.
///
/// The viewport stacks root nodes vertically. Measurement may run more than
/// once for a leaf under different constraints. Positions are relative to the
/// viewport and remain unrounded.
///
/// This is the reference path: it mounts a fresh solver tree and solves it
/// once, so it repeats all work. [`LayoutTree`] keeps that tree between solves
/// and must produce exactly these boxes.
///
/// # Errors
///
/// Rejects invalid topology, more than 128 nested nodes on a path, solver
/// failures, invalid output geometry and errors from intrinsic measurement.
pub fn solve<'a, K, E>(
    items: impl IntoIterator<Item = LayoutItem<'a, K>>,
    viewport: Size<Length>,
    measure: impl FnMut(K, Measure) -> Result<Size<Length>, E>,
) -> Result<LayoutResult<K>, LayoutError<E>>
where
    K: Copy + Eq + std::hash::Hash,
    E: std::error::Error,
{
    let mut tree = LayoutTree::new();
    tree.sync(items).map_err(LayoutError::from_infallible)?;
    let (result, _) = tree.solve(viewport, measure)?;
    Ok(result)
}

fn available_space(space: AvailableSpace) -> Available {
    match space {
        AvailableSpace::Definite(value) => Available::Definite(value),
        AvailableSpace::MinContent => Available::MinContent,
        AvailableSpace::MaxContent => Available::MaxContent,
    }
}

/// A layout solve could not produce a coherent set of boxes.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum LayoutError<E> {
    /// The input repeated a node identity.
    #[error("duplicate layout node")]
    DuplicateNode,
    /// A parent was absent or appeared after its child.
    #[error("layout parent must appear before its child")]
    MissingParent,
    /// A nested input exceeds the safe recursion limit of the solver.
    #[error("layout nesting exceeds {MAX_DEPTH} nodes")]
    TooDeep,
    /// A resolved origin was not finite.
    #[error("invalid resolved layout origin")]
    InvalidOrigin,
    /// A resolved extent was invalid.
    #[error("invalid resolved layout size")]
    InvalidSize(#[from] super::LengthError),
    /// An application could not measure a leaf.
    #[error("intrinsic measurement failed")]
    Measurement(#[source] E),
    /// The layout algorithm rejected the input.
    #[error("layout solver failed")]
    Solver(#[source] SolverError),
}

/// An opaque error from the selected layout algorithm.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct SolverError(#[source] taffy::TaffyError);

impl<E> From<taffy::TaffyError> for LayoutError<E> {
    fn from(error: taffy::TaffyError) -> Self {
        Self::Solver(SolverError(error))
    }
}

impl<E> LayoutError<E> {
    /// Widens an error that carries no application payload.
    pub fn from_infallible(error: LayoutError<std::convert::Infallible>) -> Self {
        match error {
            LayoutError::DuplicateNode => Self::DuplicateNode,
            LayoutError::MissingParent => Self::MissingParent,
            LayoutError::TooDeep => Self::TooDeep,
            LayoutError::InvalidOrigin => Self::InvalidOrigin,
            LayoutError::InvalidSize(error) => Self::InvalidSize(error),
            LayoutError::Solver(error) => Self::Solver(error),
            LayoutError::Measurement(never) => match never {},
        }
    }
}
