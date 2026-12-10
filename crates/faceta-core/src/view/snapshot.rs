//! Read-only observations of retained scene nodes.

use std::sync::Arc;

use faceta_layout::LayoutStyle;
use faceta_style::Style;

use crate::identity::{NodeId, SemanticPath};

use super::{Action, SemanticRole};

/// The phases of a retained node whose inputs changed since publication.
///
/// A presenter resolves each flag into its own work: semantic changes may
/// require layout, style changes only paint, and a reorder only moves boxes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Dirty {
    /// The accessible description or available actions changed.
    pub semantics: bool,
    /// The layout intent changed.
    pub layout: bool,
    /// The visual style changed.
    pub style: bool,
    /// The node's position among its siblings changed.
    pub moved: bool,
}

impl Dirty {
    /// Reports whether any phase is dirty.
    pub const fn any(self) -> bool {
        self.semantics || self.layout || self.style || self.moved
    }

    /// Marks every phase except movement.
    pub const fn all() -> Self {
        Self {
            semantics: true,
            layout: true,
            style: true,
            moved: false,
        }
    }

    /// Combines two dirty sets.
    pub const fn union(self, other: Self) -> Self {
        Self {
            semantics: self.semantics || other.semantics,
            layout: self.layout || other.layout,
            style: self.style || other.style,
            moved: self.moved || other.moved,
        }
    }
}

/// The fields of a snapshot other than its identity and path.
pub(super) struct Parts {
    pub(super) parent: Option<NodeId>,
    pub(super) interaction: Interaction,
    pub(super) layout: LayoutStyle,
    pub(super) style: Style,
    pub(super) caret: Option<usize>,
    pub(super) content: Option<super::RichText>,
    pub(super) semantics: Option<SemanticSnapshot>,
    pub(super) dirty: Dirty,
}

/// One node in a published snapshot, including intent, appearance and parent.
#[derive(Clone, Debug, PartialEq)]
pub struct NodeSnapshot {
    id: NodeId,
    parent: Option<NodeId>,
    path: SemanticPath,
    layout: LayoutStyle,
    style: Style,
    content: Option<super::RichText>,
    caret: Option<usize>,
    semantics: Option<SemanticSnapshot>,
    dirty: Dirty,
    interaction: Interaction,
}

/// The interaction state of one retained node at a revision.
///
/// A presenter derives hover, focus, and press styling from this instead of
/// each application binding actions for every visual state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Interaction {
    /// A pointer is over the node.
    pub hovered: bool,
    /// The node holds logical focus.
    pub focused: bool,
    /// A press started on the node and has not been released.
    pub pressed: bool,
}

impl Interaction {
    /// The neutral resting state.
    pub const REST: Self = Self {
        hovered: false,
        focused: false,
        pressed: false,
    };

    /// Reports whether any interaction flag is set.
    pub const fn is_active(self) -> bool {
        self.hovered || self.focused || self.pressed
    }
}

impl NodeSnapshot {
    pub(super) fn new(id: NodeId, path: SemanticPath, parts: Parts) -> Self {
        Self {
            id,
            parent: parts.parent,
            path,
            layout: parts.layout,
            style: parts.style,
            content: parts.content,
            caret: parts.caret,
            semantics: parts.semantics,
            dirty: parts.dirty,
            interaction: parts.interaction,
        }
    }

    /// Returns this retained instance's handle.
    pub fn id(&self) -> NodeId {
        self.id
    }

    /// Returns the parent handle, or `None` for a root.
    pub fn parent(&self) -> Option<NodeId> {
        self.parent
    }

    /// Returns the selector derived from the node's ancestry.
    pub fn path(&self) -> &SemanticPath {
        &self.path
    }

    /// Returns the declared layout without any resolved positions or sizes.
    pub fn layout(&self) -> &LayoutStyle {
        &self.layout
    }

    /// Returns the interaction state observed for the node.
    pub fn interaction(&self) -> Interaction {
        self.interaction
    }

    /// Returns the declared appearance of the node.
    pub fn style(&self) -> &Style {
        &self.style
    }

    /// Returns rich text content, if the node has any.
    pub fn content(&self) -> Option<&super::RichText> {
        self.content.as_ref()
    }

    /// Returns the plain text of the node, from content or semantics.
    pub fn text(&self) -> &str {
        self.semantics
            .as_ref()
            .map_or("", |semantics| semantics.name())
    }

    /// Returns the caret byte offset in the displayed text, if editable.
    pub fn text_caret(&self) -> Option<usize> {
        self.caret
    }

    /// Returns semantics if the author attached them to this node.
    pub fn semantics(&self) -> Option<&SemanticSnapshot> {
        self.semantics.as_ref()
    }

    /// Returns the phases that changed in the revision that produced this node.
    pub fn dirty(&self) -> Dirty {
        self.dirty
    }

    /// Compares everything a presenter observes except the dirty phase flags.
    ///
    /// Dirty flags describe the work needed to reach this node. They are not
    /// part of the projection itself, so an unchanged tree never publishes a
    /// new revision just because a phase flag differs.
    pub fn same_content(&self, other: &Self) -> bool {
        self.id == other.id
            && self.parent == other.parent
            && self.path == other.path
            && self.layout == other.layout
            && self.style == other.style
            && self.content == other.content
            && self.caret == other.caret
            && self.semantics == other.semantics
            && self.interaction == other.interaction
    }
}

/// Accessible metadata and available actions at one published revision.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SemanticSnapshot {
    role: SemanticRole,
    name: Arc<str>,
    enabled: bool,
    actions: Arc<[Action]>,
    sensitive: bool,
}

impl SemanticSnapshot {
    pub(super) fn new(
        role: SemanticRole,
        name: Arc<str>,
        enabled: bool,
        actions: Arc<[Action]>,
        sensitive: bool,
    ) -> Self {
        Self {
            role,
            name,
            enabled,
            actions,
            sensitive,
        }
    }

    /// Returns the author-defined role identifier.
    pub fn role(&self) -> SemanticRole {
        self.role
    }

    /// Returns the accessible name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Reports whether bound actions are enabled.
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Lists the semantic actions available at this revision.
    pub fn actions(&self) -> &[Action] {
        &self.actions
    }

    /// Reports whether the original name was redacted.
    pub fn is_sensitive(&self) -> bool {
        self.sensitive
    }
}
