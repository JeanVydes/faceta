//! Spatial constraints and resolved geometry for the layout solver.

use std::{collections::HashMap, hash::Hash};

use faceta_style::{Length, Size};

/// Space the solver offers along an axis during intrinsic measurement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Available {
    /// A concrete constraint in logical units.
    Definite(f32),
    /// The smallest intrinsic contribution.
    MinContent,
    /// The preferred unconstrained intrinsic contribution.
    MaxContent,
}

/// Constraints supplied to an application's leaf measurement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measure {
    /// Dimensions already fixed by the solver, in logical units.
    pub known: Size<Option<f32>>,
    /// Available space for axes that need an intrinsic size.
    pub available: Size<Available>,
}

/// A solved box in logical units relative to the viewport origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    /// Horizontal origin.
    pub x: f32,
    /// Vertical origin.
    pub y: f32,
    /// Border-box size.
    pub size: Size<Length>,
}

/// One node's layout inputs; parents must precede their children.
pub struct LayoutItem<'a, K> {
    /// Identity used to query the result and to request measurement.
    pub id: K,
    /// Parent identity, or no parent for a root.
    pub parent: Option<K>,
    /// Declared layout of this node.
    pub style: &'a super::LayoutStyle,
}

/// Resolved layout boxes keyed by the supplied node identities.
#[derive(Clone, Debug)]
pub struct LayoutResult<K> {
    boxes: HashMap<K, Bounds>,
}

impl<K> LayoutResult<K> {
    /// Builds a result from already resolved boxes.
    ///
    /// Used by presenters that reuse a previous solve instead of running the
    /// engine again.
    pub fn from_boxes(boxes: HashMap<K, Bounds>) -> Self {
        Self { boxes }
    }
}

impl<K: Eq + Hash> LayoutResult<K> {
    /// Returns the viewport-relative box of a node.
    pub fn bounds(&self, node: K) -> Option<&Bounds> {
        self.boxes.get(&node)
    }

    /// Iterates over the resolved boxes in unspecified order.
    pub fn iter(&self) -> impl Iterator<Item = (&K, &Bounds)> {
        self.boxes.iter()
    }

    /// Returns how many boxes were resolved.
    pub fn len(&self) -> usize {
        self.boxes.len()
    }

    /// Reports whether no box was resolved.
    pub fn is_empty(&self) -> bool {
        self.boxes.is_empty()
    }
}
