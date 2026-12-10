//! Composition of painted revisions and per-phase work counters.
//!
//! A presenter may skip intermediate revisions. The compositor therefore
//! keeps the net change relative to the last revision it actually applied,
//! including removed content and damage at both the old and the new bounds.
//!
//! The counters describe decisions this module actually makes. It decides
//! which boxes need damage and which recorded paint is still valid; it does
//! not rasterize anything, so it reports no rasterization.

use faceta_core::view::Bounds;

use super::Painted;

/// Counters for one composed revision.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameWork {
    /// Boxes compared against the last applied revision.
    pub visited: usize,
    /// Boxes whose painted content changed or appeared.
    pub invalidated: usize,
    /// Boxes whose recorded paint was reused unchanged.
    pub reused: usize,
    /// Damage regions produced.
    pub regions: usize,
}

/// The result of composing a new painted list.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    /// Painted boxes of the applied revision.
    pub painted: Vec<Painted>,
    /// Damage since the last applied revision.
    pub damage: Vec<Bounds>,
    /// Work counters for this composition.
    pub work: FrameWork,
}

/// Applies a painted revision on top of the last applied one.
///
/// `previous` must be the last projection the presenter actually applied. Its
/// damage was already presented, so it is not carried forward. Composing
/// revision 6 directly after 3 still covers every change: the damage spans the
/// applied bounds and the final bounds, which is everything the screen needs.
pub fn compose(previous: &Frame, next: &[Painted]) -> Frame {
    compose_with_origin(previous, &previous.painted, next)
}

/// Applies a revision while remembering what the presenter actually shows.
///
/// Use this when `displayed` differs from `previous.painted`: a presenter
/// that skipped revisions still shows an older projection, and the damage
/// must cover both that projection and the new one.
pub fn compose_with_origin(_previous: &Frame, displayed: &[Painted], next: &[Painted]) -> Frame {
    let old: std::collections::BTreeMap<_, _> = displayed
        .iter()
        .map(|painted| (painted.node, painted))
        .collect();
    let mut damage = Vec::new();
    let mut work = FrameWork::default();
    for painted in next {
        work.visited = work.visited.saturating_add(1);
        match old.get(&painted.node) {
            Some(before) if *before == painted => {
                work.reused = work.reused.saturating_add(1);
            }
            Some(before) => {
                work.invalidated = work.invalidated.saturating_add(1);
                damage.push(before.bounds);
                damage.push(painted.bounds);
            }
            None => {
                work.invalidated = work.invalidated.saturating_add(1);
                damage.push(painted.bounds);
            }
        }
    }
    for before in displayed {
        if !next.iter().any(|painted| painted.node == before.node) {
            work.invalidated = work.invalidated.saturating_add(1);
            damage.push(before.bounds);
        }
    }
    work.regions = damage.len();
    Frame {
        painted: next.to_vec(),
        damage,
        work,
    }
}

/// Creates the initial frame from a full painted list.
pub fn full(painted: Vec<Painted>) -> Frame {
    let damage = painted.iter().map(|painted| painted.bounds).collect();
    Frame {
        work: FrameWork {
            visited: painted.len(),
            invalidated: painted.len(),
            reused: 0,
            regions: painted.len(),
        },
        painted,
        damage,
    }
}
