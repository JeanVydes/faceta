//! winit event loop integration for the desktop host.
//!
//! This is the only module that knows about winit. It converts platform
//! events into the portable vocabulary in [`super::input`] and keeps surface
//! transitions in [`super::surface`]. A handler receives the normalized
//! events and owns the runtime.

use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use accesskit::{ActionHandler, ActionRequest, ActivationHandler, DeactivationHandler};
use accesskit_winit::Adapter;
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{ElementState, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{Key as WinitKey, NamedKey},
    window::{Window, WindowId},
};

use super::{
    input::{InputEvent, Modifiers, Pointer, normalize},
    surface::{SurfaceEvent, SurfaceLifecycle},
};

/// Receives normalized desktop events.
///
/// The handler owns the Faceta runtime, so the window host never mutates
/// application state directly.
pub trait DesktopHandler {
    /// Handles one normalized input event.
    fn input(&mut self, event: InputEvent);

    /// Receives the text-box-relative area where the platform may place its
    /// IME candidate window.
    ///
    /// A presenter that draws a text field forwards this to the window with
    /// [`winit::window::Window::set_ime_cursor_area`].
    fn ime_geometry(&mut self, _area: super::CaretRect) {}

    /// Draws the current projection into the window.
    ///
    /// The default does nothing, which is enough for a test window that only
    /// validates lifecycle and input. A GPU presenter creates its surface from
    /// `window` in [`DesktopHandler::attached`] and presents here.
    fn redraw(&mut self) {}

    /// Deadline for the next animation frame or application timer.
    fn next_redraw(&self) -> Option<Instant> {
        None
    }

    /// Receives the created window before the first redraw.
    ///
    /// This is where a presenter creates its surface and configures the swap
    /// chain. The window is the only platform object a handler ever sees.
    fn attached(&mut self, _window: &Arc<Window>) {}

    /// Reports the current surface lifecycle.
    fn surface(&mut self, _lifecycle: SurfaceLifecycle) {}

    /// Called once when the window closes.
    fn closing(&mut self) {}

    /// Returns the current accessible tree, if one has been published.
    fn accessibility_tree(&self) -> Option<accesskit::TreeUpdate> {
        None
    }

    /// Handles an accessibility action request on the retained node.
    fn accessibility_action(&mut self, _node: u64, _action: accesskit::Action) {}

    /// Reports that the accessibility adapter was deactivated.
    fn accessibility_deactivated(&mut self) {}
}

/// Static configuration for one desktop window.
#[derive(Clone, Debug)]
pub struct DesktopConfig {
    /// Window title.
    pub title: String,
    /// Logical initial size.
    pub size: (u32, u32),
    /// Close automatically after this duration, used by tests and demos.
    pub close_after: Option<Duration>,
}

impl Default for DesktopConfig {
    fn default() -> Self {
        Self {
            title: "Faceta".to_owned(),
            size: (640, 480),
            close_after: None,
        }
    }
}

/// Runs the event loop until the window closes.
///
/// # Errors
///
/// Returns an error when no event loop or window can be created, which
/// happens on a host without a display server.
pub fn run<H: DesktopHandler>(config: DesktopConfig, handler: H) -> Result<(), DesktopError> {
    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut app = Desktop {
        config,
        handler,
        window: None,
        accessibility: None,
        accessibility_requests: Arc::new(Mutex::new(Vec::new())),
        lifecycle: SurfaceLifecycle::Detached,
        modifiers: Modifiers::default(),
        pointer: Pointer::default(),
        started: Instant::now(),
    };
    event_loop.run_app(&mut app)?;
    Ok(())
}

/// The desktop host for one window.
pub struct Desktop<H> {
    config: DesktopConfig,
    handler: H,
    window: Option<Arc<Window>>,
    accessibility: Option<Adapter>,
    accessibility_requests: Arc<Mutex<Vec<AccessibilityRequest>>>,
    lifecycle: SurfaceLifecycle,
    modifiers: Modifiers,
    pointer: Pointer,
    started: Instant,
}

impl<H: DesktopHandler> Desktop<H> {
    fn transition(&mut self, event: SurfaceEvent) {
        let next = self.lifecycle.apply(event);
        if next != self.lifecycle {
            self.lifecycle = next;
            self.handler.surface(next);
        }
    }

    /// Forwards queued accessibility requests to the handler.
    fn drain_accessibility(&mut self) {
        let requests = match self.accessibility_requests.lock() {
            Ok(mut requests) => std::mem::take(&mut *requests),
            Err(poisoned) => std::mem::take(&mut *poisoned.into_inner()),
        };
        for request in requests {
            match request {
                AccessibilityRequest::Action { node, action } => {
                    self.handler.accessibility_action(node, action);
                }
                AccessibilityRequest::Deactivated => {
                    self.handler.accessibility_deactivated();
                }
            }
        }
    }

    fn publish_tree(&mut self) {
        let Some(adapter) = self.accessibility.as_mut() else {
            return;
        };
        adapter.update_if_active(|| self.handler.accessibility_tree().unwrap_or(empty_tree()));
    }
}

impl<H: DesktopHandler> ApplicationHandler for Desktop<H> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attributes = Window::default_attributes()
            .with_title(self.config.title.clone())
            .with_inner_size(LogicalSize::new(
                f64::from(self.config.size.0),
                f64::from(self.config.size.1),
            ));
        match event_loop.create_window(attributes.with_visible(false)) {
            Ok(window) => {
                let window = Arc::new(window);
                // The adapter must exist before the window is shown. Action
                // requests are queued for the handler, which owns the runtime.
                let requests = Arc::clone(&self.accessibility_requests);
                self.accessibility = Some(Adapter::with_direct_handlers(
                    event_loop,
                    &window,
                    Bridge {
                        requests: Arc::clone(&requests),
                        kind: BridgeKind::Activation,
                    },
                    Bridge {
                        requests,
                        kind: BridgeKind::Action,
                    },
                    Bridge {
                        requests: Arc::new(Mutex::new(Vec::new())),
                        kind: BridgeKind::Deactivation,
                    },
                ));
                window.set_visible(true);
                window.request_redraw();
                self.handler.attached(&window);
                self.window = Some(window);
                self.transition(SurfaceEvent::Created);
                self.transition(SurfaceEvent::Acquired);
            }
            Err(_) => event_loop.exit(),
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if let (Some(adapter), Some(window)) = (self.accessibility.as_mut(), self.window.as_ref()) {
            adapter.process_event(window, &event);
        }
        match event {
            WindowEvent::CloseRequested => {
                self.transition(SurfaceEvent::Closing);
                self.handler.closing();
                event_loop.exit();
            }
            WindowEvent::Resized(size) => {
                let scale = self
                    .window
                    .as_ref()
                    .map_or(1.0, |window| window.scale_factor());
                self.handler.input(InputEvent::Resized {
                    width: size.width as f32,
                    height: size.height as f32,
                    scale,
                });
            }
            WindowEvent::ScaleFactorChanged { .. } => {
                if let Some(window) = &self.window {
                    let size = window.inner_size();
                    self.handler.input(InputEvent::Resized {
                        width: size.width as f32,
                        height: size.height as f32,
                        scale: window.scale_factor(),
                    });
                }
            }
            WindowEvent::Focused(focused) => {
                self.handler.input(InputEvent::FocusChanged(focused));
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                let state = modifiers.state();
                self.modifiers = Modifiers {
                    shift: state.shift_key(),
                    control: state.control_key(),
                    alt: state.alt_key(),
                    super_key: state.super_key(),
                };
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let named = match &event.logical_key {
                    WinitKey::Named(named) => Some(*named),
                    _ => None,
                };
                let code = match named {
                    Some(NamedKey::Enter) => "Enter",
                    Some(NamedKey::Tab) => "Tab",
                    Some(NamedKey::Escape) => "Escape",
                    Some(NamedKey::Space) => "Space",
                    Some(NamedKey::Backspace) => "Backspace",
                    Some(NamedKey::Delete) => "Delete",
                    Some(NamedKey::Home) => "Home",
                    Some(NamedKey::End) => "End",
                    Some(NamedKey::PageUp) => "PageUp",
                    Some(NamedKey::PageDown) => "PageDown",
                    Some(NamedKey::ArrowLeft) => "ArrowLeft",
                    Some(NamedKey::ArrowRight) => "ArrowRight",
                    Some(NamedKey::ArrowUp) => "ArrowUp",
                    Some(NamedKey::ArrowDown) => "ArrowDown",
                    _ => "Character",
                };
                let text = event.text.as_ref().and_then(|text| {
                    let mut chars = text.chars();
                    let first = chars.next()?;
                    chars.next().is_none().then_some(first)
                });
                let Some(key) = normalize(code, text, self.modifiers) else {
                    return;
                };
                match event.state {
                    ElementState::Pressed => self.handler.input(InputEvent::KeyPressed {
                        key,
                        modifiers: self.modifiers,
                    }),
                    ElementState::Released => {
                        self.handler.input(InputEvent::KeyReleased { key });
                    }
                }
            }
            WindowEvent::Ime(ime) => match ime {
                winit::event::Ime::Commit(text) => self.handler.input(InputEvent::Text(text)),
                winit::event::Ime::Preedit(text, range) => {
                    self.handler.input(InputEvent::Preedit { text, range });
                }
                winit::event::Ime::Enabled | winit::event::Ime::Disabled => {}
            },
            WindowEvent::CursorMoved { position, .. } => {
                self.pointer = Pointer {
                    x: position.x as f32,
                    y: position.y as f32,
                };
                self.handler.input(InputEvent::PointerMoved(self.pointer));
            }
            WindowEvent::MouseInput { state, .. } => {
                let pointer = self.pointer;
                let event = match state {
                    ElementState::Pressed => InputEvent::PointerPressed(pointer),
                    ElementState::Released => InputEvent::PointerReleased(pointer),
                };
                self.handler.input(event);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let delta_y = match delta {
                    winit::event::MouseScrollDelta::LineDelta(_, lines) => lines * 20.0,
                    winit::event::MouseScrollDelta::PixelDelta(position) => position.y as f32,
                };
                self.handler.input(InputEvent::Scrolled { delta_y });
            }
            WindowEvent::RedrawRequested => {
                self.drain_accessibility();
                self.handler.redraw();
                self.publish_tree();
                return;
            }
            _ => return,
        }
        // A presenter only draws on RedrawRequested, so every handled event
        // asks for one more frame. A wait-based loop would otherwise show
        // stale state after input.
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(limit) = self.config.close_after
            && self.started.elapsed() >= limit
        {
            self.transition(SurfaceEvent::Closing);
            self.handler.closing();
            event_loop.exit();
            return;
        }
        let now = Instant::now();
        let frame = self.handler.next_redraw();
        let frame_due = frame.is_some_and(|deadline| deadline <= now);
        if frame_due && let Some(window) = &self.window {
            window.request_redraw();
        }
        let close = self
            .config
            .close_after
            .and_then(|limit| self.started.checked_add(limit));
        let next = frame
            .filter(|deadline| *deadline > now)
            .into_iter()
            .chain(close)
            .min();
        event_loop.set_control_flow(next.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }
}

/// A desktop window could not be created or run.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum DesktopError {
    /// The platform event loop failed.
    #[error("desktop event loop failed")]
    EventLoop(#[from] winit::error::EventLoopError),
}

/// A request from an assistive technology, queued for the runtime owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessibilityRequest {
    /// An action was requested on one accessible node.
    Action {
        /// Numeric identity from the accessible tree.
        node: u64,
        /// Requested action.
        action: accesskit::Action,
    },
    /// The platform adapter was deactivated.
    Deactivated,
}

/// Which callback a bridge instance serves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BridgeKind {
    Activation,
    Action,
    Deactivation,
}

/// The accessibility callbacks required by the winit adapter.
///
/// The handler owns the runtime, and these callbacks may run on any thread, so
/// the bridge only queues requests.
struct Bridge {
    requests: Arc<Mutex<Vec<AccessibilityRequest>>>,
    kind: BridgeKind,
}

impl Bridge {
    fn push(&self, request: AccessibilityRequest) {
        match self.requests.lock() {
            Ok(mut requests) => requests.push(request),
            Err(poisoned) => poisoned.into_inner().push(request),
        }
    }
}

impl ActivationHandler for Bridge {
    fn request_initial_tree(&mut self) -> Option<accesskit::TreeUpdate> {
        let _ = self.kind;
        None
    }
}

impl ActionHandler for Bridge {
    fn do_action(&mut self, request: ActionRequest) {
        self.push(AccessibilityRequest::Action {
            node: request.target_node.0,
            action: request.action,
        });
    }
}

impl DeactivationHandler for Bridge {
    fn deactivate_accessibility(&mut self) {
        self.push(AccessibilityRequest::Deactivated);
    }
}

fn empty_tree() -> accesskit::TreeUpdate {
    let root = accesskit::NodeId(0);
    accesskit::TreeUpdate {
        nodes: vec![(root, accesskit::Node::new(accesskit::Role::Window))],
        tree: Some(accesskit::Tree::new(root)),
        focus: root,
        tree_id: accesskit::TreeId::ROOT,
    }
}
