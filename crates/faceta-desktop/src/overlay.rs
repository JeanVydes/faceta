//! Overlay routing: modal dialogs, popovers, and menus.
//!
//! Overlays separate logical ancestry from presentation placement. A dialog's
//! node may be a child of the root for layout purposes while its focus scope
//! is modal, and a popover is dismissed by the first outside press or an
//! explicit dismiss action.
//!
//! This module owns only the policy, not the drawing. A presenter decides
//! where an overlay appears; the runtime decides what it traps and when it
//! closes.

use std::collections::BTreeSet;

use faceta_core::{identity::NodeId, interaction::Focus};

/// How an overlay participates in interaction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum OverlayKind {
    /// Blocks interaction outside itself and traps focus.
    Modal,
    /// Closes on the first press outside or on dismiss.
    Popover,
    /// Closes on selection, dismiss, or an outside press.
    Menu,
    /// Informational, never takes focus.
    Tooltip,
}

/// One open overlay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Overlay {
    /// Root node of the overlay.
    pub node: NodeId,
    /// Interaction policy.
    pub kind: OverlayKind,
    /// Whether an outside press closes it.
    pub dismiss_on_outside: bool,
}

impl Overlay {
    /// Creates a modal overlay that traps focus and ignores outside presses.
    pub fn modal(node: NodeId) -> Self {
        Self {
            node,
            kind: OverlayKind::Modal,
            dismiss_on_outside: false,
        }
    }

    /// Creates a popover that closes on an outside press.
    pub fn popover(node: NodeId) -> Self {
        Self {
            node,
            kind: OverlayKind::Popover,
            dismiss_on_outside: true,
        }
    }

    /// Creates a menu that closes on an outside press.
    pub fn menu(node: NodeId) -> Self {
        Self {
            node,
            kind: OverlayKind::Menu,
            dismiss_on_outside: true,
        }
    }
}

/// A stack of open overlays, innermost last.
#[derive(Clone, Debug, Default)]
pub struct Overlays {
    stack: Vec<Open>,
}

/// An overlay plus the nodes that belong to its subtree.
#[derive(Clone, Debug)]
struct Open {
    overlay: Overlay,
    members: BTreeSet<NodeId>,
}

/// What a press did to the overlay stack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PressOutcome {
    /// The press landed inside the innermost overlay.
    Inside,
    /// The press landed outside and closed the returned overlay.
    Dismissed(NodeId),
    /// The press landed outside a modal overlay, which consumed it.
    Blocked(NodeId),
    /// No overlay is open.
    NoOverlay,
}

impl Overlays {
    /// Creates an empty overlay stack.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the innermost overlay, if any.
    pub fn top(&self) -> Option<Overlay> {
        self.stack.last().map(|open| open.overlay)
    }

    /// Reports whether a modal overlay is open.
    pub fn is_modal(&self) -> bool {
        self.stack
            .iter()
            .any(|open| open.overlay.kind == OverlayKind::Modal)
    }

    /// Pushes an overlay and registers its members in a focus scope.
    ///
    /// A modal overlay opens a modal scope, so the previous focus is
    /// remembered and restored when it closes.
    pub fn open(
        &mut self,
        overlay: Overlay,
        focus: &mut Focus,
        members: impl IntoIterator<Item = NodeId>,
    ) {
        let mut set: BTreeSet<NodeId> = members.into_iter().collect();
        set.insert(overlay.node);
        match overlay.kind {
            OverlayKind::Modal => focus.push_modal(overlay.node, set.iter().copied()),
            OverlayKind::Popover | OverlayKind::Menu => {
                for member in &set {
                    focus.admit_root(*member);
                }
                focus.focus(overlay.node).ok();
            }
            OverlayKind::Tooltip => {}
        }
        self.stack.push(Open {
            overlay,
            members: set,
        });
    }

    /// Closes the innermost overlay and restores focus if it was modal.
    ///
    /// Returns the closed overlay, or `None` when nothing is open.
    pub fn close(&mut self, focus: &mut Focus) -> Option<Overlay> {
        let open = self.stack.pop()?;
        if open.overlay.kind == OverlayKind::Modal {
            focus.pop_scope();
        }
        Some(open.overlay)
    }

    /// Routes a pointer press at a node against the overlay stack.
    ///
    /// A press inside the innermost overlay is delivered normally. A press
    /// outside closes a dismissible overlay or is blocked by a modal one.
    pub fn press(&mut self, target: Option<NodeId>, focus: &mut Focus) -> PressOutcome {
        let Some(overlay) = self.top() else {
            return PressOutcome::NoOverlay;
        };
        if let Some(target) = target
            && self.contains(target)
        {
            return PressOutcome::Inside;
        }
        match overlay.kind {
            OverlayKind::Modal => PressOutcome::Blocked(overlay.node),
            _ if overlay.dismiss_on_outside || overlay.kind == OverlayKind::Popover => {
                self.close(focus);
                PressOutcome::Dismissed(overlay.node)
            }
            _ => PressOutcome::Blocked(overlay.node),
        }
    }

    /// Reports whether a node belongs to the innermost overlay's subtree.
    pub fn contains(&self, target: NodeId) -> bool {
        self.stack
            .last()
            .is_some_and(|open| open.members.contains(&target))
    }

    /// Returns how many overlays are open.
    pub fn len(&self) -> usize {
        self.stack.len()
    }

    /// Reports whether no overlay is open.
    pub fn is_empty(&self) -> bool {
        self.stack.is_empty()
    }
}
