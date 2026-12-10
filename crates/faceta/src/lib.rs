//! Public facade for Faceta's portable UI, presenters, and control API.

pub use faceta_core as core;

/// Builds a node and its children.
///
/// ```
/// use faceta::{core::{identity::NodeKey, view::Node}, view};
/// let tree: Node<()> = view! {
///     Node::new(NodeKey::from_static("root")) => [
///         Node::new(NodeKey::from_static("a")),
///         Node::new(NodeKey::from_static("b")),
///     ]
/// };
/// assert_eq!(tree.child_count(), 2);
/// ```
#[macro_export]
macro_rules! view {
    ($node:expr $(,)?) => { $node };
    ($node:expr, [ $($child:expr),* $(,)? ] $(,)?) => {
        $node.children([ $($child),* ])
    };
    ($node:expr => [ $($child:expr),* $(,)? ] $(,)?) => {
        $node.children([ $($child),* ])
    };
}
pub use faceta_icon as icon;
pub use faceta_layout as layout;
pub use faceta_svg as svg;

pub use faceta_style as style;

#[cfg(feature = "components")]
pub use faceta_components as components;
#[cfg(feature = "desktop")]
pub use faceta_desktop as desktop;
#[cfg(feature = "headless")]
pub use faceta_headless as headless;
#[cfg(feature = "inspect")]
pub use faceta_inspect as inspect;
#[cfg(feature = "terminal")]
pub use faceta_terminal as terminal;
