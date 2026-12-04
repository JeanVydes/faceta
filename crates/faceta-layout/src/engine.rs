//! Portable layout solving with no renderer, fonts, or native windows.

mod style;

use std::{collections::HashMap, hash::Hash};

use taffy::prelude::{AvailableSpace, NodeId, TaffyTree};

use super::{Available, Bounds, LayoutStyle, Length, LengthError, Measure, Size};

/// One node's layout inputs; parents must precede their children.
pub struct LayoutItem<'a, K> {
    /// Identity used to query the result and to request measurement.
    pub id: K,
    /// Parent identity, or no parent for a root.
    pub parent: Option<K>,
    /// Declared layout of this node.
    pub style: &'a LayoutStyle,
}

/// Resolved layout boxes keyed by the supplied node identities.
pub struct LayoutResult<K> {
    boxes: HashMap<K, Bounds>,
}

impl<K: Eq + Hash> LayoutResult<K> {
    /// Returns the viewport-relative box of a node.
    pub fn bounds(&self, node: K) -> Option<&Bounds> {
        self.boxes.get(&node)
    }
}

#[derive(Clone, Copy)]
struct Entry<K> {
    id: K,
    parent: Option<K>,
    solver: NodeId,
    depth: usize,
}

const MAX_DEPTH: usize = 128;

/// Solves flex and grid layout over ordered nodes with application measurements.
///
/// The viewport stacks root nodes vertically. Measurement may run more than
/// once for a leaf under different constraints. Positions are relative to the
/// viewport and remain unrounded. A solve starts with a fresh layout tree.
///
/// # Errors
///
/// Rejects invalid topology, more than 128 nested nodes on a path, solver
/// failures, invalid output geometry and errors from intrinsic measurement.
pub fn solve<'a, K, E>(
    items: impl IntoIterator<Item = LayoutItem<'a, K>>,
    viewport: Size<Length>,
    mut measure: impl FnMut(K, Measure) -> Result<Size<Length>, E>,
) -> Result<LayoutResult<K>, LayoutError<E>>
where
    K: Copy + Eq + Hash,
    E: std::error::Error,
{
    let mut tree = TaffyTree::new();
    tree.disable_rounding();
    let viewport_style = LayoutStyle {
        size: Size::new(
            super::Dimension::Length(viewport.width),
            super::Dimension::Length(viewport.height),
        ),
        ..LayoutStyle::default()
    };
    let root = tree.new_leaf(style::convert(&viewport_style))?;
    let entries = mount(items, &mut tree, root)?;
    measure_tree(&mut tree, root, viewport, &mut measure)?;
    geometry(&tree, &entries)
}

fn mount<'a, K: Copy + Eq + Hash, E>(
    items: impl IntoIterator<Item = LayoutItem<'a, K>>,
    tree: &mut TaffyTree<K>,
    root: NodeId,
) -> Result<Vec<Entry<K>>, LayoutError<E>> {
    let mut entries = Vec::new();
    let mut mounted: HashMap<K, Entry<K>> = HashMap::new();
    for item in items {
        if mounted.contains_key(&item.id) {
            return Err(LayoutError::DuplicateNode);
        }
        let (parent_id, depth) = match item.parent {
            None => (root, 1),
            Some(parent) => {
                let entry = mounted.get(&parent).ok_or(LayoutError::MissingParent)?;
                (entry.solver, entry.depth + 1)
            }
        };
        if depth > MAX_DEPTH {
            return Err(LayoutError::TooDeep);
        }

        let solver = tree.new_leaf_with_context(style::convert(item.style), item.id)?;
        tree.add_child(parent_id, solver)?;
        let entry = Entry {
            id: item.id,
            parent: item.parent,
            solver,
            depth,
        };
        mounted.insert(item.id, entry);
        entries.push(entry);
    }
    Ok(entries)
}

fn measure_tree<K: Copy, E: std::error::Error>(
    tree: &mut TaffyTree<K>,
    root: NodeId,
    viewport: Size<Length>,
    measure: &mut impl FnMut(K, Measure) -> Result<Size<Length>, E>,
) -> Result<(), LayoutError<E>> {
    let mut failure = None;
    let space = taffy::Size {
        width: AvailableSpace::Definite(viewport.width.get()),
        height: AvailableSpace::Definite(viewport.height.get()),
    };
    tree.compute_layout_with_measure(root, space, |input, _, node, style| {
        taffy::compute_leaf_layout(
            input,
            style,
            |_, _| 0.0,
            |known, available| {
                let Some(node) = node.as_deref() else {
                    return taffy::Size::ZERO;
                };
                if failure.is_some() {
                    return taffy::Size::ZERO;
                }
                let constraints = Measure {
                    known: Size::new(known.width, known.height),
                    available: Size::new(
                        available_space(available.width),
                        available_space(available.height),
                    ),
                };
                match measure(*node, constraints) {
                    Ok(size) => taffy::Size {
                        width: size.width.get(),
                        height: size.height.get(),
                    },
                    Err(error) => {
                        failure = Some(error);
                        taffy::Size::ZERO
                    }
                }
            },
        )
    })?;
    failure.map_or(Ok(()), |error| Err(LayoutError::Measurement(error)))
}

fn available_space(space: AvailableSpace) -> Available {
    match space {
        AvailableSpace::Definite(value) => Available::Definite(value),
        AvailableSpace::MinContent => Available::MinContent,
        AvailableSpace::MaxContent => Available::MaxContent,
    }
}

fn geometry<K: Copy + Eq + Hash, E>(
    tree: &TaffyTree<K>,
    entries: &[Entry<K>],
) -> Result<LayoutResult<K>, LayoutError<E>> {
    let mut boxes: HashMap<K, Bounds> = HashMap::with_capacity(entries.len());
    for entry in entries {
        let layout = tree.layout(entry.solver)?;
        let (parent_x, parent_y) = match entry.parent {
            Some(parent) => {
                let bounds = boxes.get(&parent).ok_or(LayoutError::MissingParent)?;
                (bounds.x, bounds.y)
            }
            None => (0.0, 0.0),
        };
        let x = parent_x + layout.location.x;
        let y = parent_y + layout.location.y;
        if !x.is_finite() || !y.is_finite() {
            return Err(LayoutError::InvalidOrigin);
        }
        let size = Size::new(
            Length::new(layout.size.width)?,
            Length::new(layout.size.height)?,
        );
        boxes.insert(entry.id, Bounds { x, y, size });
    }
    Ok(LayoutResult { boxes })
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
    InvalidSize(#[from] LengthError),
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
