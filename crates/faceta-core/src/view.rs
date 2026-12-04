//! Composable view nodes, their optional semantics, and immutable observations.

mod collection;
mod node;
mod rich;
mod semantics;
mod snapshot;

pub use collection::{Scroll, ScrollCommand, VirtualList};
pub use node::Node;
pub(crate) use node::Properties;
pub use rich::{RichText, TextSpan};
pub use semantics::Semantics;
pub use snapshot::{Dirty, Interaction, NodeSnapshot, SemanticSnapshot};

/// The component type of a node.
///
/// Two nodes with the same key under the same parent are the same retained
/// instance only when their kind also matches. Applications define their own
/// kinds, such as `"panel"` or `"button"`, and the runtime treats them as
/// opaque.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct NodeKind(&'static str);

impl NodeKind {
    /// Creates a kind from a component-defined name.
    pub const fn new(name: &'static str) -> Self {
        Self(name)
    }

    /// Returns the component-defined name.
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

/// An extensible role identifier defined by a component library.
///
/// The runtime treats both parts as opaque. Components own their role
/// vocabulary and use a namespace to distinguish it from other libraries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SemanticRole {
    namespace: &'static str,
    name: &'static str,
}

impl SemanticRole {
    /// Creates a role in a component library's namespace.
    pub const fn new(namespace: &'static str, name: &'static str) -> Self {
        Self { namespace, name }
    }

    /// Returns the namespace that owns the role.
    pub const fn namespace(self) -> &'static str {
        self.namespace
    }

    /// Returns the name within the owning namespace.
    pub const fn name(self) -> &'static str {
        self.name
    }
}

/// A semantic interaction addressed to a control.
///
/// Actions are the closed vocabulary that input, accessibility, agents, and
/// tests all dispatch through. A node advertises only the actions it binds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Action {
    /// Invoke the control's default action.
    Activate,
    /// The control received logical focus.
    Focus,
    /// The control lost logical focus.
    Blur,
    /// A pointer or key went down on the control.
    Press,
    /// The press ended on the control.
    Release,
    /// The pointer entered the control.
    Hover,
    /// The pointer left the control.
    Leave,
    /// The control's value changed.
    Change,
    /// The control's value was submitted.
    Submit,
    /// The control was dismissed, such as a dialog closing.
    Dismiss,
    /// The control was scrolled.
    Scroll,
}

impl Action {
    /// Every action in the vocabulary, in declaration order.
    pub const ALL: &'static [Self] = &[
        Self::Activate,
        Self::Focus,
        Self::Blur,
        Self::Press,
        Self::Release,
        Self::Hover,
        Self::Leave,
        Self::Change,
        Self::Submit,
        Self::Dismiss,
        Self::Scroll,
    ];

    /// Returns the stable wire name used by the control API.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Activate => "activate",
            Self::Focus => "focus",
            Self::Blur => "blur",
            Self::Press => "press",
            Self::Release => "release",
            Self::Hover => "hover",
            Self::Leave => "leave",
            Self::Change => "change",
            Self::Submit => "submit",
            Self::Dismiss => "dismiss",
            Self::Scroll => "scroll",
        }
    }

    /// Parses a wire name, returning `None` for an unknown action.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .copied()
            .find(|action| action.name() == name)
    }
}

/// A retained control could not perform the requested action.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ActionError {
    /// The control is currently disabled.
    #[error("control is disabled")]
    Disabled,
    /// The control does not implement the requested action.
    #[error("control does not support this action")]
    Unsupported,
}

/// Placeholder published in place of a sensitive accessible name.
pub const REDACTED: &str = "[redacted]";

/// Re-exported layout intent carried by every node.
pub use faceta_layout::{Bounds, LayoutResult, LayoutStyle};
