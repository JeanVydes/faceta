//! One application definition, run on every portable host.
//!
//! The same counter is mounted in the headless host, drawn into terminal
//! cells, and laid out at desktop size. Only the hosts differ, which is the
//! point: the application code is written once.

use faceta::{
    core::{
        identity::NodeKey,
        runtime::{Application, Limits, Update},
        view::{Action, Node, NodeKind, SemanticRole, Semantics},
    },
    headless::Headless,
    layout::{Axis, LayoutStyle, Length, Size},
    style::{Border, Color, Style},
};
use faceta_desktop::layout;
use faceta_terminal::{Cells, FrameOptions, draw};

const BUTTON: SemanticRole = SemanticRole::new("shared.example", "button");

struct Shared {
    trigger: NodeKey,
}

#[derive(Default)]
struct State {
    presses: u32,
}

impl Application for Shared {
    type State = State;
    type Message = ();
    type Effect = ();

    fn view(&self, state: &State) -> Vec<Node<()>> {
        let button = Node::new(self.trigger.clone())
            .kind(NodeKind::new("button"))
            .layout(LayoutStyle::flex(Axis::Horizontal).padding(Length::units(2)))
            .style(
                Style::new()
                    .background(Color::rgb(37, 99, 235))
                    .border(Border::all(Length::units(1), Color::rgb(1, 2, 3))),
            )
            .semantics(
                Semantics::new(BUTTON, format!("presses {}", state.presses))
                    .bind(Action::Activate, || ()),
            );
        vec![
            Node::new(NodeKey::from_static("root"))
                .kind(NodeKind::new("panel"))
                .layout(LayoutStyle::flex(Axis::Vertical))
                .children([button]),
        ]
    }

    fn update(&self, state: &mut State, (): (), _: &mut Update<'_, (), ()>) {
        state.presses = state.presses.saturating_add(1);
    }
}

fn app() -> Shared {
    Shared {
        trigger: NodeKey::from_static("trigger"),
    }
}

fn snapshot() -> Result<std::sync::Arc<faceta::core::runtime::Snapshot>, Box<dyn std::error::Error>>
{
    Ok(Headless::new(app(), State::default(), Limits::default())?
        .runtime()
        .snapshot())
}

#[test]
fn headless_publishes_the_shared_projection() -> Result<(), Box<dyn std::error::Error>> {
    let snapshot = snapshot()?;
    assert_eq!(snapshot.nodes().len(), 2);
    let button = snapshot
        .find(&"/root/trigger".parse()?)
        .ok_or("missing button")?;
    assert_eq!(
        button.semantics().map(|semantics| semantics.role()),
        Some(BUTTON)
    );
    Ok(())
}

#[test]
fn terminal_draws_the_shared_projection() -> Result<(), Box<dyn std::error::Error>> {
    let snapshot = snapshot()?;
    let viewport = Size::new(Length::units(40), Length::units(10));
    let solved = layout(&snapshot, viewport)?;
    let cells: Cells = draw(
        &snapshot,
        &solved,
        FrameOptions {
            width: 40,
            height: 10,
            capabilities: faceta_terminal::Capabilities::FULL,
            background: None,
        },
    );
    let lines = cells.lines();
    assert!(
        lines.iter().any(|line| line.contains("presses 0")),
        "{lines:?}"
    );
    Ok(())
}

#[test]
fn terminal_borders_use_box_glyphs_with_an_ascii_fallback() -> Result<(), Box<dyn std::error::Error>>
{
    let snapshot = snapshot()?;
    let viewport = Size::new(Length::units(20), Length::units(4));
    let solved = layout(&snapshot, viewport)?;
    let frame = |capabilities| {
        draw(
            &snapshot,
            &solved,
            FrameOptions {
                width: 20,
                height: 4,
                capabilities,
                background: None,
            },
        )
        .lines()
    };
    let unicode = frame(faceta_terminal::Capabilities::FULL);
    assert!(unicode.iter().any(|line| line.contains('┌')), "{unicode:?}");
    let plain = frame(faceta_terminal::Capabilities::PLAIN);
    assert!(plain.iter().any(|line| line.contains('+')), "{plain:?}");
    assert!(!plain.iter().any(|line| line.contains('┌')), "{plain:?}");
    Ok(())
}

#[test]
fn desktop_lays_out_the_shared_projection() -> Result<(), Box<dyn std::error::Error>> {
    let snapshot = snapshot()?;
    let viewport = Size::new(Length::units(640), Length::units(480));
    let solved = layout(&snapshot, viewport)?;
    for node in snapshot.nodes() {
        assert!(solved.bounds(node.id()).is_some());
    }
    Ok(())
}
