//! Text runs keep each node's own origin.
//!
//! Consecutive nodes often share a font, size, and color (every line of a code
//! block, for instance). Runs must still be grouped per node, because each
//! run carries one origin and its glyphs are relative to it; merging across
//! nodes paints the later node's glyphs at the earlier node's origin.

#![cfg(feature = "gpu")]

use faceta::{
    core::{
        identity::NodeKey,
        runtime::{Application, Limits, Update},
        view::{Node, SemanticRole, Semantics},
    },
    headless::Headless,
    layout::{Axis, Dimension, LayoutStyle, Length, Size},
    style::{Style, TextStyle},
};
use faceta_desktop::{TextRuns, layout, shape};

struct Code;

impl Application for Code {
    type State = ();
    type Message = ();
    type Effect = ();

    fn view(&self, (): &()) -> Vec<Node<()>> {
        let mono = TextStyle::new().size(Length::units(12)).family("monospace");
        let line = |key, text| {
            Node::new(key)
                .layout(LayoutStyle::flex(Axis::Horizontal).size(Size::new(
                    Dimension::Fill,
                    Dimension::Length(Length::units(18)),
                )))
                .style(Style::new().text(mono))
                .semantics(Semantics::new(SemanticRole::new("reference", "line"), text))
        };
        vec![
            Node::new(NodeKey::from_static("root"))
                .layout(
                    LayoutStyle::flex(Axis::Vertical)
                        .size(Size::new(Dimension::Fill, Dimension::Fill)),
                )
                .child(line(NodeKey::from_static("l0"), "let x = 1;"))
                .child(line(NodeKey::from_static("l1"), "x")),
        ]
    }

    fn update(&self, (): &mut (), (): (), _: &mut Update<'_, (), ()>) {}
}

#[test]
fn consecutive_nodes_never_share_a_run() -> Result<(), Box<dyn std::error::Error>> {
    let host = Headless::new(Code, (), Limits::default())?;
    let snapshot = host.runtime().snapshot();
    let solved = layout(&snapshot, Size::new(Length::units(400), Length::units(200)))?;
    let runs = TextRuns::new().collect(&snapshot, &solved, |_| true);

    let mono = TextStyle::new().size(Length::units(12)).family("monospace");
    let first = shape("let x = 1;", &mono, Length::units(400))?;
    let second = shape("x", &mono, Length::units(400))?;
    let mut counts: Vec<usize> = runs.iter().map(|run| run.glyphs.len()).collect();
    counts.sort_unstable();
    let mut expected = vec![first.glyphs.len(), second.glyphs.len()];
    expected.sort_unstable();
    assert_eq!(
        counts,
        expected,
        "each node's glyphs must stay in its own run, got {} runs",
        runs.len()
    );
    assert_eq!(runs.len(), 2, "one run per node");
    let origins: Vec<(f32, f32)> = runs.iter().map(|run| run.origin).collect();
    assert_ne!(
        origins.first(),
        origins.get(1),
        "runs from different nodes must keep their own origins"
    );
    Ok(())
}
