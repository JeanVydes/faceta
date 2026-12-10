//! Routes platform input to semantic actions on retained nodes.
//!
//! The router owns the small amount of interaction state that must persist
//! between events: which node the pointer is over, which node is pressed, and
//! which node has logical focus. Every transition is explicit, and it emits
//! the actions a node may have bound, in a defined order:
//!
//! - pointer enter: `Hover`
//! - pointer leave: `Leave`
//! - pointer press: `Press`
//! - pointer release over the pressed node: `Release`, then `Activate`
//! - focus gain: `Focus`
//! - focus loss: `Blur`
//!
//! A release outside the pressed node emits `Release` without `Activate`, and
//! a press on another node cancels the previous one first.

use crate::{
    identity::NodeId,
    input::{Direction, InputEvent, Key, Modifiers, Pointer},
    runtime::{ActionRequest, Payload, Revision, Snapshot},
    text::Edit,
    view::{Action, LayoutResult},
};
use faceta_layout::{Bounds, Length};

/// One action emitted by the router, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Emitted {
    /// Retained node that receives the action.
    pub target: NodeId,
    /// Action to dispatch.
    pub action: Action,
    /// Data that caused the action, when any.
    pub payload: Payload,
}

impl Emitted {
    /// Converts the emission into a revision-guarded request.
    pub fn request(&self, revision: Revision) -> ActionRequest {
        ActionRequest::new(self.target, self.action)
            .with_payload(self.payload.clone())
            .at_revision(revision)
    }
}

/// A node's resolved box, used for pointer hit testing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HitArea {
    /// Retained node.
    pub node: NodeId,
    /// Resolved box in logical units.
    pub bounds: Bounds,
}

impl HitArea {
    /// Creates a hit area.
    pub fn new(node: NodeId, bounds: Bounds) -> Self {
        Self { node, bounds }
    }

    /// Reports whether the pointer is inside the box.
    pub fn contains(&self, pointer: Pointer) -> bool {
        pointer.x >= self.bounds.x
            && pointer.y >= self.bounds.y
            && pointer.x < self.bounds.x + self.bounds.size.width.get()
            && pointer.y < self.bounds.y + self.bounds.size.height.get()
    }
}

/// Returns the topmost hit area under a pointer.
///
/// Later entries are considered on top, matching paint order.
pub fn topmost(areas: &[HitArea], pointer: Pointer) -> Option<NodeId> {
    areas
        .iter()
        .rev()
        .find(|area| area.contains(pointer))
        .map(|area| area.node)
}

/// Interaction state that persists between events.
#[derive(Clone, Debug, Default)]
pub struct Router {
    hovered: Option<NodeId>,
    pressed: Option<NodeId>,
    focused: Option<NodeId>,
}

impl Router {
    /// Creates a router with no active interaction.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the node under the pointer, if any.
    pub fn hovered(&self) -> Option<NodeId> {
        self.hovered
    }

    /// Returns the node currently pressed, if any.
    pub fn pressed(&self) -> Option<NodeId> {
        self.pressed
    }

    /// Returns the last node that received logical focus.
    pub fn focused(&self) -> Option<NodeId> {
        self.focused
    }

    /// Routes one input event against the current geometry.
    ///
    /// `areas` are in paint order: later entries are on top.
    pub fn route(&mut self, event: &InputEvent, areas: &[HitArea]) -> Vec<Emitted> {
        match event {
            InputEvent::PointerMoved(pointer) => self.pointer_moved(*pointer, areas),
            InputEvent::PointerPressed(pointer) => self.pointer_pressed(*pointer, areas),
            InputEvent::PointerReleased(pointer) => self.pointer_released(*pointer, areas),
            InputEvent::KeyPressed { key, modifiers } => self.key_pressed(*key, *modifiers),
            InputEvent::FocusChanged(false) => self.window_blurred(),
            _ => Vec::new(),
        }
    }

    /// Moves logical focus and emits `Blur` then `Focus`.
    ///
    /// Returns nothing when the target already holds focus.
    pub fn focus(&mut self, target: Option<NodeId>) -> Vec<Emitted> {
        if self.focused == target {
            return Vec::new();
        }
        let mut emitted = Vec::new();
        if let Some(previous) = self.focused {
            emitted.push(Emitted {
                target: previous,
                action: Action::Blur,
                payload: Payload::None,
            });
        }
        self.focused = target;
        if let Some(next) = target {
            emitted.push(Emitted {
                target: next,
                action: Action::Focus,
                payload: Payload::None,
            });
        }
        emitted
    }

    /// Drops transient interaction, keeping focus.
    ///
    /// Called when the window loses focus: a press cannot continue and the
    /// pointer is no longer meaningful.
    pub fn window_blurred(&mut self) -> Vec<Emitted> {
        let mut emitted = Vec::new();
        if let Some(pressed) = self.pressed.take() {
            emitted.push(Emitted {
                target: pressed,
                action: Action::Release,
                payload: Payload::None,
            });
        }
        if let Some(hovered) = self.hovered.take() {
            emitted.push(Emitted {
                target: hovered,
                action: Action::Leave,
                payload: Payload::None,
            });
        }
        emitted
    }

    fn pointer_moved(&mut self, pointer: Pointer, areas: &[HitArea]) -> Vec<Emitted> {
        let under = topmost(areas, pointer);
        if under == self.hovered {
            return Vec::new();
        }
        let mut emitted = Vec::new();
        if let Some(previous) = self.hovered {
            emitted.push(Emitted {
                target: previous,
                action: Action::Leave,
                payload: Payload::None,
            });
        }
        self.hovered = under;
        if let Some(next) = under {
            emitted.push(Emitted {
                target: next,
                action: Action::Hover,
                payload: Payload::None,
            });
        }
        emitted
    }

    fn pointer_pressed(&mut self, pointer: Pointer, areas: &[HitArea]) -> Vec<Emitted> {
        let under = topmost(areas, pointer);
        let mut emitted = Vec::new();
        if let Some(previous) = self.pressed.take() {
            emitted.push(Emitted {
                target: previous,
                action: Action::Release,
                payload: Payload::None,
            });
        }
        if let Some(target) = under {
            self.pressed = Some(target);
            emitted.push(Emitted {
                target,
                action: Action::Press,
                payload: Payload::None,
            });
        }
        emitted
    }

    fn pointer_released(&mut self, pointer: Pointer, areas: &[HitArea]) -> Vec<Emitted> {
        let under = topmost(areas, pointer);
        let pressed = self.pressed.take();
        let mut emitted = Vec::new();
        if let Some(pressed) = pressed {
            emitted.push(Emitted {
                target: pressed,
                action: Action::Release,
                payload: Payload::None,
            });
            // Activation requires release over the same node.
            if under == Some(pressed) {
                emitted.push(Emitted {
                    target: pressed,
                    action: Action::Activate,
                    payload: Payload::None,
                });
            }
        }
        emitted
    }

    /// Routes one event against a projection, using the actions nodes bind.
    ///
    /// This is the host-independent entry point: pointer hit areas come from
    /// the solved layout, and keyboard intent is resolved from the focused
    /// node's semantics instead of a per-application key table.
    pub fn route_snapshot(
        &mut self,
        event: &InputEvent,
        snapshot: &Snapshot,
        areas: &[HitArea],
    ) -> Vec<Emitted> {
        let bound = |id: NodeId, action: Action| {
            snapshot
                .nodes()
                .iter()
                .find(|node| node.id() == id)
                .and_then(|node| node.semantics())
                .is_some_and(|semantics| {
                    semantics.is_enabled() && semantics.actions().contains(&action)
                })
        };
        let mut emitted = match event {
            InputEvent::KeyPressed { key, modifiers } => {
                self.key_intent(*key, *modifiers, snapshot)
            }
            InputEvent::Text(text) => self
                .focused
                .filter(|focused| bound(*focused, Action::Change))
                .map(|target| Emitted {
                    target,
                    action: Action::Change,
                    payload: Payload::Text(text.clone()),
                })
                .into_iter()
                .collect(),
            InputEvent::PointerPressed(pointer) => {
                // A press focuses what it lands on, so typing follows the click.
                if let Some(target) = topmost(areas, *pointer) {
                    self.focus(Some(target));
                }
                let pressed = self.route(event, areas);
                // A press outside an open menu dismisses it, while the pressed
                // node still receives its own action.
                if let Some(menu) = snapshot.nodes().iter().find(|node| {
                    node.semantics().is_some_and(|semantics| {
                        semantics.role().name() == "menu"
                            && semantics.actions().contains(&Action::Dismiss)
                    })
                }) {
                    let inside = pressed.iter().any(|emitted| {
                        let mut current = Some(emitted.target);
                        while let Some(id) = current {
                            if id == menu.id() {
                                return true;
                            }
                            current = snapshot
                                .nodes()
                                .iter()
                                .find(|node| node.id() == id)
                                .and_then(crate::view::NodeSnapshot::parent);
                        }
                        false
                    });
                    if !inside {
                        let mut dismissed = vec![Emitted {
                            target: menu.id(),
                            action: Action::Dismiss,
                            payload: Payload::None,
                        }];
                        dismissed.extend(pressed);
                        return dismissed
                            .into_iter()
                            .filter(|item| bound(item.target, item.action))
                            .collect();
                    }
                }
                pressed
            }
            _ => self.route(event, areas),
        };
        emitted.retain(|item| bound(item.target, item.action));
        emitted
    }

    /// Moves initial focus without emitting an event.
    ///
    /// A host uses this before the first frame so typing reaches the field.
    pub fn set_initial_focus(&mut self, target: NodeId) {
        self.focused = Some(target);
    }

    /// Resolves a key against the focused node's bound actions.
    fn key_intent(&mut self, key: Key, modifiers: Modifiers, snapshot: &Snapshot) -> Vec<Emitted> {
        let order: Vec<NodeId> = snapshot
            .nodes()
            .iter()
            .filter(|node| {
                node.semantics().is_some_and(|semantics| {
                    semantics.is_enabled()
                        && semantics
                            .actions()
                            .iter()
                            .any(|action| *action != Action::Dismiss)
                })
            })
            .map(crate::view::NodeSnapshot::id)
            .collect();
        if key == Key::Tab {
            if order.is_empty() {
                return Vec::new();
            }
            let current = self
                .focused
                .and_then(|focused| order.iter().position(|node| *node == focused));
            let index = if modifiers.shift {
                match current {
                    Some(0) | None => order.len() - 1,
                    Some(index) => index - 1,
                }
            } else {
                match current {
                    Some(index) => (index + 1) % order.len(),
                    None => 0,
                }
            };
            let Some(next) = order.get(index).copied() else {
                return Vec::new();
            };
            return self.focus(Some(next));
        }
        let Some(focused) = self.focused else {
            return Vec::new();
        };
        // Escape reaches an open overlay even while a field keeps focus: the
        // menu owns dismissal, not the control the caret is in.
        if key == Key::Escape {
            let target = snapshot
                .nodes()
                .iter()
                .rev()
                .find(|node| {
                    node.semantics().is_some_and(|semantics| {
                        semantics.is_enabled() && semantics.actions().contains(&Action::Dismiss)
                    })
                })
                .map(crate::view::NodeSnapshot::id);
            if let Some(target) = target {
                return vec![Emitted {
                    target,
                    action: Action::Dismiss,
                    payload: Payload::None,
                }];
            }
        }
        let semantics = snapshot
            .nodes()
            .iter()
            .find(|node| node.id() == focused)
            .and_then(crate::view::NodeSnapshot::semantics);
        let has = |action: Action| {
            semantics.is_some_and(|semantics| {
                semantics.is_enabled() && semantics.actions().contains(&action)
            })
        };
        let (action, payload) = match key {
            Key::Enter | Key::Space if has(Action::Submit) => (Action::Submit, Payload::None),
            Key::Enter | Key::Space => (Action::Activate, Payload::None),
            Key::Escape => (Action::Dismiss, Payload::None),
            Key::Backspace => (Action::Change, Payload::Edit(Edit::Backspace)),
            Key::Delete => (Action::Change, Payload::Edit(Edit::Delete)),
            Key::Home => (Action::Change, Payload::Edit(Edit::Home)),
            Key::End => (Action::Change, Payload::Edit(Edit::End)),
            Key::Arrow(Direction::Backward) => (Action::Change, Payload::Edit(Edit::Left)),
            Key::Arrow(Direction::Forward) => (Action::Change, Payload::Edit(Edit::Right)),
            Key::Character(ch) if !modifiers.control && !modifiers.super_key => {
                (Action::Change, Payload::Edit(Edit::Insert(ch)))
            }
            _ => return Vec::new(),
        };
        vec![Emitted {
            target: focused,
            action,
            payload,
        }]
    }

    fn key_pressed(&mut self, key: Key, modifiers: Modifiers) -> Vec<Emitted> {
        let Some(focused) = self.focused else {
            return Vec::new();
        };
        let (action, payload) = match key {
            Key::Enter | Key::Space => (Action::Activate, Payload::None),
            Key::Escape => (Action::Dismiss, Payload::None),
            Key::Character(ch) if !modifiers.control && !modifiers.super_key => {
                (Action::Change, Payload::Text(ch.to_string()))
            }
            Key::Backspace | Key::Delete => (Action::Change, Payload::Key(format!("{key:?}"))),
            _ => return Vec::new(),
        };
        vec![Emitted {
            target: focused,
            action,
            payload,
        }]
    }
}

/// Builds hit areas from the interactive nodes of a projection.
///
/// Only nodes that bind an action can receive pointer input, and a zero-area
/// box cannot contain a point, so both are filtered out here.
pub fn hit_areas(snapshot: &Snapshot, solved: &LayoutResult<NodeId>) -> Vec<HitArea> {
    snapshot
        .nodes()
        .iter()
        .filter_map(|node| {
            let bounds = solved.bounds(node.id()).copied()?;
            let interactive = node
                .semantics()
                .is_some_and(|semantics| !semantics.actions().is_empty());
            (interactive && bounds.size.width.get() > 0.0 && bounds.size.height.get() > 0.0)
                .then_some(HitArea::new(node.id(), bounds))
        })
        .collect()
}

/// Returns the size of a box as a width and height pair.
pub fn extent(bounds: Bounds) -> (Length, Length) {
    (bounds.size.width, bounds.size.height)
}
