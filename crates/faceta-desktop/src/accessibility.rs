//! Accessible tree projection for platform bridges.
//!
//! The projection is a plain description of roles, names, states, and actions
//! that a bridge such as AccessKit can translate. Keeping it independent of
//! the bridge makes it testable without a native accessibility server.

use faceta_core::{
    identity::NodeId,
    runtime::Snapshot,
    view::{Action, NodeSnapshot},
};

/// One accessible element derived from a retained node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Element {
    /// Retained node this element describes.
    pub node: NodeId,
    /// Parent element, or `None` for a root.
    pub parent: Option<NodeId>,
    /// Accessible role name, namespaced as `namespace.role`.
    pub role: String,
    /// Accessible name, already redacted when sensitive.
    pub name: String,
    /// Whether the element can be interacted with.
    pub enabled: bool,
    /// Actions the element advertises.
    pub actions: Vec<Action>,
    /// Whether the element's value is sensitive.
    pub sensitive: bool,
}

/// Projects the accessible elements of one revision in tree order.
///
/// Nodes without semantics are structural and produce no element, but their
/// children keep their real parent so the tree stays connected.
pub fn project(snapshot: &Snapshot) -> Vec<Element> {
    snapshot.nodes().iter().filter_map(element).collect()
}

fn element(node: &NodeSnapshot) -> Option<Element> {
    let semantics = node.semantics()?;
    Some(Element {
        node: node.id(),
        parent: node.parent(),
        role: format!(
            "{}.{}",
            semantics.role().namespace(),
            semantics.role().name()
        ),
        name: semantics.name().to_owned(),
        enabled: semantics.is_enabled(),
        actions: semantics.actions().to_vec(),
        sensitive: semantics.is_sensitive(),
    })
}
