//! Typed queries over an immutable logical revision.

use faceta_core::{
    identity::SemanticPath,
    runtime::Snapshot,
    view::{LayoutStyle, NodeSnapshot, SemanticRole},
};

/// A live control observation borrowed from an immutable logical revision.
pub struct Target<'a> {
    revision: faceta_core::runtime::Revision,
    node: &'a NodeSnapshot,
}

impl<'a> Target<'a> {
    /// Finds a control at the supplied revision by its canonical selector.
    pub fn find(snapshot: &'a Snapshot, path: &SemanticPath) -> Option<Self> {
        Some(Self {
            revision: snapshot.revision(),
            node: snapshot.find(path)?,
        })
    }

    /// Returns the immutable observation used to resolve this target.
    pub fn node(&self) -> &'a NodeSnapshot {
        self.node
    }

    /// Returns the revision this target was observed at.
    pub fn revision(&self) -> faceta_core::runtime::Revision {
        self.revision
    }

    /// Creates a semantic action guarded by the observed logical revision.
    pub fn request(
        &self,
        action: faceta_core::view::Action,
    ) -> faceta_core::runtime::ActionRequest {
        faceta_core::runtime::ActionRequest::new(self.node.id(), action).at_revision(self.revision)
    }
}

/// Queries grouped by role over one revision.
pub struct Tree<'a> {
    snapshot: &'a Snapshot,
}

impl<'a> Tree<'a> {
    /// Wraps a published revision for queries.
    pub fn new(snapshot: &'a Snapshot) -> Self {
        Self { snapshot }
    }

    /// Iterates over nodes with a role.
    pub fn by_role(&self, role: SemanticRole) -> impl Iterator<Item = &'a NodeSnapshot> {
        self.snapshot.nodes().iter().filter(move |node| {
            node.semantics()
                .is_some_and(|semantics| semantics.role() == role)
        })
    }

    /// Iterates over the direct children of a path.
    pub fn children(&self, path: &SemanticPath) -> impl Iterator<Item = &'a NodeSnapshot> {
        let parent = self.snapshot.find(path).map(|node| node.id());
        self.snapshot
            .nodes()
            .iter()
            .filter(move |node| parent.is_some() && node.parent() == parent)
    }

    /// Returns a page of nodes after a stable offset.
    pub fn page(&self, offset: usize, limit: usize) -> &'a [NodeSnapshot] {
        let nodes = self.snapshot.nodes();
        let start = offset.min(nodes.len());
        let end = start.saturating_add(limit).min(nodes.len());
        nodes.get(start..end).unwrap_or(&[])
    }

    /// Returns a page projected to just the fields a caller asked for.
    pub fn page_of(&self, offset: usize, limit: usize, fields: Fields) -> Vec<Projected<'a>> {
        self.page(offset, limit)
            .iter()
            .map(|node| Projected { node, fields })
            .collect()
    }

    /// Returns the number of nodes in this revision.
    pub fn len(&self) -> usize {
        self.snapshot.nodes().len()
    }

    /// Reports whether the revision has no nodes.
    pub fn is_empty(&self) -> bool {
        self.snapshot.nodes().is_empty()
    }
}

/// Which fields a projection includes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fields {
    /// Include the semantic path.
    pub path: bool,
    /// Include the accessible role and name.
    pub semantics: bool,
    /// Include the declared layout.
    pub layout: bool,
}

impl Fields {
    /// Every field.
    pub const ALL: Self = Self {
        path: true,
        semantics: true,
        layout: true,
    };
}

/// A node observed through a field selection.
pub struct Projected<'a> {
    node: &'a NodeSnapshot,
    fields: Fields,
}

impl<'a> Projected<'a> {
    /// Returns the underlying node.
    pub fn node(&self) -> &'a NodeSnapshot {
        self.node
    }

    /// Returns the path when selected.
    pub fn path(&self) -> Option<&'a SemanticPath> {
        self.fields.path.then_some(self.node.path())
    }

    /// Returns the role and name when selected.
    pub fn semantics(&self) -> Option<(&'a str, &'a str)> {
        if !self.fields.semantics {
            return None;
        }
        self.node
            .semantics()
            .map(|semantics| (semantics.role().name(), semantics.name()))
    }

    /// Returns the declared layout when selected.
    pub fn layout(&self) -> Option<&'a LayoutStyle> {
        self.fields.layout.then_some(self.node.layout())
    }
}
