//! The incremental cache must agree with the reference layout.

use faceta::{
    core::{
        identity::NodeKey,
        runtime::{Application, Command, Limits, Update},
        view::{Node, NodeKind, SemanticRole, Semantics},
    },
    headless::Headless,
    layout::{Axis, Dimension, LayoutStyle, Length, Size},
    style::{Color, Style, TextStyle},
};
use faceta_desktop::{LayoutCache, layout};

const WIDTHS: [u16; 3] = [60, 120, 90];
const SIZES: [u16; 3] = [10, 14, 22];

/// A state change that either repaints, reflows, edits text or changes a font.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Paint,
    Resize,
    Edit,
    Font,
    Toggle,
}

/// One step per publish, repeated, so the test knows what the next solve sees.
const SEQUENCE: [Step; 6] = [
    Step::Paint,
    Step::Resize,
    Step::Edit,
    Step::Paint,
    Step::Font,
    Step::Toggle,
];

fn step_at(index: usize) -> Step {
    SEQUENCE
        .get(index % SEQUENCE.len())
        .copied()
        .unwrap_or(Step::Paint)
}

struct Mutating;

/// Every input the view reads, so a step changes exactly what it names.
#[derive(Default)]
struct State {
    step: usize,
    highlighted: bool,
    row_visible: bool,
    text: String,
    size: usize,
    width: usize,
}

impl State {
    /// Applies the step at the current index, exactly as a real app would.
    fn advance(&mut self) {
        match step_at(self.step) {
            Step::Paint => self.highlighted = !self.highlighted,
            Step::Resize => self.width = self.width.saturating_add(1) % WIDTHS.len(),
            Step::Edit => self.text.push('!'),
            Step::Font => self.size = self.size.saturating_add(1) % SIZES.len(),
            Step::Toggle => self.row_visible = !self.row_visible,
        }
        self.step = self.step.saturating_add(1);
    }
}

impl Application for Mutating {
    type State = State;
    type Message = ();
    type Effect = ();

    fn view(&self, state: &State) -> Vec<Node<()>> {
        let background = if state.highlighted {
            Color::rgb(9, 9, 9)
        } else {
            Color::rgb(1, 2, 3)
        };
        let text = if state.text.is_empty() {
            "hello".to_owned()
        } else {
            state.text.clone()
        };
        let size = SIZES.get(state.size % SIZES.len()).copied().unwrap_or(10);
        let width = WIDTHS
            .get(state.width % WIDTHS.len())
            .copied()
            .unwrap_or(60);
        let scroller = LayoutStyle::flex(Axis::Vertical)
            .size(Size::new(
                Dimension::Length(Length::units(width)),
                Dimension::Length(Length::units(40)),
            ))
            .scrolling(Size::new(0.0, 10.0));
        let rows = (0..4).map(|index| {
            let mut row = Node::new(NodeKey::from_static(match index {
                0 => "r0",
                1 => "r1",
                2 => "r2",
                _ => "r3",
            }))
            .layout(LayoutStyle {
                size: Size::new(Dimension::Fill, Dimension::Length(Length::units(20))),
                ..LayoutStyle::default()
            });
            if state.row_visible || index != 3 {
                row = row.semantics(Semantics::new(
                    SemanticRole::new("test", "row"),
                    format!("row {index}"),
                ));
            }
            row
        });
        let label = Node::new(NodeKey::from_static("label"))
            .kind(NodeKind::new("label"))
            .style(Style::new().text(TextStyle::new().size(Length::units(size))))
            .semantics(Semantics::new(SemanticRole::new("test", "label"), text));
        vec![
            Node::new(NodeKey::from_static("panel"))
                .layout(
                    LayoutStyle::flex(Axis::Vertical)
                        .gap(Length::units(4))
                        .size(Size::new(Dimension::Fill, Dimension::Fill)),
                )
                .style(Style::new().background(background))
                .child(
                    Node::new(NodeKey::from_static("scroll"))
                        .layout(scroller)
                        .children(rows),
                )
                .child(label),
        ]
    }

    fn update(&self, state: &mut State, (): (), _: &mut Update<'_, (), ()>) {
        state.advance();
    }
}

#[test]
fn incremental_solves_match_the_reference() -> Result<(), Box<dyn std::error::Error>> {
    let mut host = Headless::new(Mutating, State::default(), Limits::default())?;
    let viewport = Size::new(Length::units(300), Length::units(200));
    let mut cache = LayoutCache::new();
    let mut previous = None;

    for step in 0..24 {
        let snapshot = host.runtime().snapshot();
        let (incremental, work) = cache.solve(&snapshot, viewport)?;
        let reference = layout(&snapshot, viewport)?;
        assert_eq!(incremental.len(), reference.len(), "step {step}");
        for (id, expected) in reference.iter() {
            assert_eq!(
                incremental.bounds(*id),
                Some(expected),
                "step {step}: node {id:?}"
            );
        }
        // A paint-only step changed nothing the solver reads.
        if previous == Some(Step::Paint) {
            assert!(!work.solver_ran, "step {step}: a paint-only change solved");
            assert_eq!(
                work.measured, 0,
                "step {step}: a paint-only change measured"
            );
        }
        previous = Some(step_at(step));
        host.submit(Command::Message(()))?;
        host.step()?;
    }
    Ok(())
}

#[test]
fn a_measurement_generation_invalidates_text() -> Result<(), Box<dyn std::error::Error>> {
    let host = Headless::new(Mutating, State::default(), Limits::default())?;
    let viewport = Size::new(Length::units(300), Length::units(200));
    let mut cache = LayoutCache::new();
    let snapshot = host.runtime().snapshot();
    cache.solve(&snapshot, viewport)?;

    assert!(cache.invalidated(&snapshot, viewport).is_empty());
    let bumped = cache.generation().saturating_add(1);
    cache.set_generation(bumped);
    assert!(!cache.invalidated(&snapshot, viewport).is_empty());
    let (_, work) = cache.solve(&snapshot, viewport)?;
    assert!(work.solver_ran, "a font generation change must solve");
    Ok(())
}
