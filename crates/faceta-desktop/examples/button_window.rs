//! Presents a single composed button in a real window through Vello and wgpu.
//!
//! The handler owns the runtime and the renderer. Any key press activates the
//! button and the window closes on its own, so the example also works in CI
//! with a virtual display.
//!
//! ```sh
//! cargo run -p faceta-desktop --features gpu --example button_window
//! ```

use std::{error::Error, sync::Arc, time::Duration};

use faceta::{
    core::{
        identity::{NodeKey, SemanticPath},
        runtime::{ActionRequest, Application, Command, Limits, Update},
        view::{Action, Node, NodeKind, SemanticRole, Semantics},
    },
    headless::Headless,
    layout::{Axis, LayoutStyle, Length, Size},
    style::{Color, Style},
};
use faceta_desktop::{DesktopConfig, DesktopHandler, InputEvent, SurfaceLifecycle, run};
use faceta_render::{GpuRenderer, paint_boxes, scene};
use winit::window::Window;

const BUTTON: SemanticRole = SemanticRole::new("example", "button");

struct Button;

#[derive(Default)]
struct State {
    presses: u32,
}

impl Application for Button {
    type State = State;
    type Message = ();
    type Effect = ();

    fn view(&self, state: &State) -> Vec<Node<()>> {
        let label = format!("presses {}", state.presses);
        vec![
            Node::new(NodeKey::from_static("background"))
                .kind(NodeKind::new("panel"))
                .layout(LayoutStyle::flex(Axis::Vertical).padding(Length::units(8)))
                .style(Style::new().background(Color::rgb(24, 24, 27)))
                .child(
                    Node::new(NodeKey::from_static("button"))
                        .kind(NodeKind::new("button"))
                        .layout(LayoutStyle::flex(Axis::Horizontal).padding(Length::units(6)))
                        .style(
                            Style::new()
                                .background(Color::rgb(37, 99, 235))
                                .rounded(Length::units(4)),
                        )
                        .semantics(Semantics::new(BUTTON, label).bind(Action::Activate, || ())),
                ),
        ]
    }

    fn update(&self, state: &mut State, (): (), _: &mut Update<'_, (), ()>) {
        state.presses = state.presses.saturating_add(1);
    }
}

struct Presenter {
    host: Headless<Button>,
    renderer: Option<GpuRenderer>,
    size: (u32, u32),
}

impl DesktopHandler for Presenter {
    fn attached(&mut self, window: &Arc<Window>) {
        let size = window.inner_size();
        self.size = (size.width.max(1), size.height.max(1));
        self.renderer = GpuRenderer::attach(Arc::clone(window), self.size.0, self.size.1).ok();
    }

    fn input(&mut self, event: InputEvent) {
        match event {
            InputEvent::Resized { width, height, .. } => {
                self.size = (width.max(1.0) as u32, height.max(1.0) as u32);
                if let Some(renderer) = self.renderer.as_mut() {
                    renderer.resize(self.size.0, self.size.1);
                }
            }
            InputEvent::KeyPressed { .. } => {
                let snapshot = self.host.runtime().snapshot();
                let Ok(path) = "/background/button".parse::<SemanticPath>() else {
                    return;
                };
                if let Some(node) = snapshot.find(&path) {
                    let request = ActionRequest::new(node.id(), Action::Activate)
                        .at_revision(snapshot.revision());
                    let _ = self.host.submit(Command::Action(request));
                    let _ = self.host.step();
                }
            }
            _ => {}
        }
    }

    fn redraw(&mut self) {
        let Some(renderer) = self.renderer.as_mut() else {
            return;
        };
        let snapshot = self.host.runtime().snapshot();
        let viewport = Size::new(
            Length::new(self.size.0 as f32).unwrap_or(Length::ZERO),
            Length::new(self.size.1 as f32).unwrap_or(Length::ZERO),
        );
        let Ok(solved) = faceta_desktop::layout(&snapshot, viewport) else {
            return;
        };
        let painted = paint_boxes(&snapshot, &solved);
        let _ = renderer.present(&scene(&painted));
    }

    fn surface(&mut self, lifecycle: SurfaceLifecycle) {
        if lifecycle == SurfaceLifecycle::Ready {
            self.redraw();
        }
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let host = Headless::new(Button, State::default(), Limits::default())?;
    run(
        DesktopConfig {
            title: "Faceta button".to_owned(),
            size: (320, 120),
            close_after: Some(Duration::from_millis(1500)),
        },
        Presenter {
            host,
            renderer: None,
            size: (320, 120),
        },
    )?;
    Ok(())
}
