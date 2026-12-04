//! Author-defined components and scoped context.
//!
//! A component is an ordinary type or function-like value that turns props
//! into an [`Node`]. Context carries values down a subtree without threading
//! them through every parameter, and is scoped: a value provided inside a
//! scope is gone when the scope ends.
//!
//! This crate ships no component catalog. Applications and libraries define
//! their own components on top of nodes, layout, style, and semantics.

use std::any::{Any, TypeId};

use crate::view::Node;

/// Values visible to a subtree during one view evaluation.
///
/// Frames are searched from the innermost outward, so an inner provider
/// shadows an outer one with the same type.
#[derive(Default)]
pub struct Context {
    frames: Vec<Vec<(TypeId, Box<dyn Any>)>>,
}

impl Context {
    /// Creates a context with one empty frame.
    pub fn new() -> Self {
        Self {
            frames: vec![Vec::new()],
        }
    }

    /// Provides a value for the rest of the current scope.
    ///
    /// Providing the same type again in the same frame shadows the earlier
    /// value.
    pub fn provide<T: 'static>(&mut self, value: T) {
        let frame = self.frames.last_mut();
        if let Some(frame) = frame {
            frame.push((TypeId::of::<T>(), Box::new(value)));
        }
    }

    /// Looks a value up from the innermost frame outward.
    pub fn get<T: 'static>(&self) -> Option<&T> {
        self.frames.iter().rev().find_map(|frame| {
            frame
                .iter()
                .rev()
                .find(|(id, _)| *id == TypeId::of::<T>())
                .and_then(|(_, value)| value.downcast_ref::<T>())
        })
    }

    /// Runs `body` in a nested scope, discarding values it provides.
    pub fn scope<R>(&mut self, body: impl FnOnce(&Context) -> R) -> R {
        self.frames.push(Vec::new());
        let result = body(&*self);
        self.frames.pop();
        result
    }

    /// Provides one value for the duration of `body`.
    pub fn with<T: 'static, R>(&mut self, value: T, body: impl FnOnce(&Context) -> R) -> R {
        self.frames.push(vec![(TypeId::of::<T>(), Box::new(value))]);
        let result = body(&*self);
        self.frames.pop();
        result
    }
}

/// A reusable piece of interface defined by an application or library.
pub trait Component {
    /// Messages its nodes produce.
    type Message;

    /// Builds the node tree for the current props and context.
    fn view(&self, context: &Context) -> Node<Self::Message>;
}

/// Renders a component into a node.
pub fn render<C: Component>(component: &C, context: &Context) -> Node<C::Message> {
    component.view(context)
}
