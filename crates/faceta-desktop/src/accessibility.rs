//! Platform accessibility projection.
//!
//! The projection is a plain description of roles, names, states, and actions
//! that a bridge translates. Keeping it independent of the bridge makes it
//! testable without a native accessibility server.

use faceta_core::{identity::NodeId, runtime::Snapshot, view::Action, view::NodeSnapshot};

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

/// Turns a projection into an AccessKit tree update.
///
/// A synthetic root groups every element, because AccessKit needs exactly one
/// root and Faceta allows several roots in one projection.
pub fn tree_update(snapshot: &Snapshot) -> accesskit::TreeUpdate {
    use accesskit::{Node, NodeId as AxId, Role, Tree, TreeUpdate};

    let elements = project(snapshot);
    let root = AxId(0);
    let mut nodes = Vec::with_capacity(elements.len() + 1);
    let mut root_node = Node::new(Role::Window);
    root_node.set_label("Faceta");

    let mut children = Vec::new();
    for element in &elements {
        let id = AxId(element.node.accesskit_id());
        let mut node = Node::new(role(&element.role));
        node.set_label(element.name.clone());
        if !element.enabled {
            node.set_disabled();
        }
        if element.actions.contains(&Action::Activate) {
            node.add_action(accesskit::Action::Click);
        }
        let parent = element
            .parent
            .map_or(root, |parent| AxId(parent.accesskit_id()));
        node.set_bounds(accesskit::Rect::default());
        nodes.push((id, node));
        if parent == root {
            children.push(id);
        } else if let Some((_, parent_node)) =
            nodes.iter_mut().find(|(candidate, _)| *candidate == parent)
        {
            parent_node.push_child(id);
        } else {
            children.push(id);
        }
    }
    root_node.set_children(children);
    nodes.insert(0, (root, root_node));

    TreeUpdate {
        nodes,
        tree: Some(Tree::new(root)),
        focus: root,
        tree_id: accesskit::TreeId::ROOT,
    }
}

fn role(name: &str) -> accesskit::Role {
    match name.rsplit('.').next().unwrap_or(name) {
        "button" => accesskit::Role::Button,
        "dialog" => accesskit::Role::Dialog,
        "field" | "text_field" => accesskit::Role::TextInput,
        "label" => accesskit::Role::Label,
        "panel" => accesskit::Role::GenericContainer,
        _ => accesskit::Role::Unknown,
    }
}
