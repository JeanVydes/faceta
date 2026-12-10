//! Retained paint fragments: recorded drawing commands reused until an input
//! that affects them changes.
//!
//! Reusing a fragment avoids *recording* work. It says nothing about
//! rasterization or GPU textures, which are separate properties with separate
//! evidence (see `architecture/rendering.md`).

use faceta_core::identity::NodeId;

use super::Painted;

/// Everything that affects the recorded commands of one fragment.
///
/// Geometry, every visual property of the painted box, and the clip decision
/// participate. Resource generations (fonts, images, device) are added by the
/// caller through [`FragmentKey::with_generation`], because only the backend
/// knows which resources a fragment consumed.
#[derive(Clone, Debug, PartialEq)]
pub struct FragmentKey {
    painted: Painted,
    generation: u64,
}

impl FragmentKey {
    /// Builds the key of one painted box at the current resource generation.
    pub fn new(painted: &Painted) -> Self {
        Self {
            painted: painted.clone(),
            generation: 0,
        }
    }

    /// Records that the fragment depends on a resource generation.
    ///
    /// A replaced font, image or GPU device must produce a different key, so
    /// retained commands are never reused across an incompatible resource.
    pub fn with_generation(mut self, generation: u64) -> Self {
        self.generation = generation;
        self
    }

    /// Returns the retained node this fragment belongs to.
    pub fn node(&self) -> NodeId {
        self.painted.node
    }

    /// Returns the painted box the fragment records.
    pub fn painted(&self) -> &Painted {
        &self.painted
    }
}

/// Counters for one fragment pass.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FragmentWork {
    /// Fragments compared.
    pub visited: usize,
    /// Fragments whose key was unchanged and whose commands were reused.
    pub retained: usize,
    /// Fragments recorded again because their key changed.
    pub recorded: usize,
    /// Fragments dropped because their node disappeared.
    pub removed: usize,
}

/// What one fragment pass produced.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FragmentPass {
    /// Keys of the retained fragments, in paint order.
    pub retained: Vec<FragmentKey>,
    /// Work counters for this pass.
    pub work: FragmentWork,
}

/// Compares a new painted list against the retained fragments.
///
/// A fragment is retained when its key is unchanged; it is recorded again when
/// any input changed; and it is removed when its node is no longer painted.
/// The counters describe exactly those decisions, so a retained count is
/// evidence that recording was avoided, not that rasterization was.
pub fn retain(previous: &[FragmentKey], next: &[Painted]) -> FragmentPass {
    let mut work = FragmentWork::default();
    let mut retained = Vec::with_capacity(next.len());
    for painted in next {
        work.visited = work.visited.saturating_add(1);
        let key = FragmentKey::new(painted);
        match previous
            .iter()
            .find(|before| before.node() == key.node())
        {
            Some(before) if before.painted() == key.painted() => {
                work.retained = work.retained.saturating_add(1);
                retained.push(before.clone().with_generation(key.generation));
            }
            _ => {
                work.recorded = work.recorded.saturating_add(1);
                retained.push(key);
            }
        }
    }
    for before in previous {
        if !next.iter().any(|painted| painted.node == before.node()) {
            work.removed = work.removed.saturating_add(1);
        }
    }
    FragmentPass { retained, work }
}
