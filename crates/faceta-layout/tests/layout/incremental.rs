//! Incremental solves must equal the reference solve.

use std::{convert::Infallible, error::Error, io};

use faceta_layout::{
    Axis, Dimension, LayoutItem, LayoutResult, LayoutStyle, LayoutTree, Size, solve,
};

use super::{
    fixtures::viewport,
    mutation::{Rng, items, measure, mutate, projection, text_map},
};

fn solve_all(
    nodes: &[super::mutation::Node],
    size: Size<faceta_layout::Length>,
) -> Result<LayoutResult<u16>, Box<dyn Error>> {
    let text = text_map(nodes);
    Ok(solve(items(nodes), size, |id, constraints| {
        Ok::<_, Infallible>(measure(id, &text, constraints))
    })?)
}

fn assert_same(
    incremental: &LayoutResult<u16>,
    reference: &LayoutResult<u16>,
    step: usize,
) -> Result<(), Box<dyn Error>> {
    assert_eq!(
        incremental.len(),
        reference.len(),
        "step {step}: node count"
    );
    for (id, expected) in reference.iter() {
        let actual = incremental
            .bounds(*id)
            .ok_or_else(|| io::Error::other(format!("step {step}: missing {id}")))?;
        assert_eq!(actual, expected, "step {step}: node {id}");
    }
    Ok(())
}

#[test]
fn a_seeded_mutation_sequence_matches_the_reference() -> Result<(), Box<dyn Error>> {
    let mut rng = Rng(0x5EED);
    let mut generation = 0_u16;
    let mut nodes = projection(&mut rng);
    let base = viewport(120, 90);
    let mut tree: LayoutTree<u16> = LayoutTree::new();
    tree.sync(items(&nodes))?;

    for step in 0..40 {
        mutate(&mut rng, &mut nodes, &mut generation);
        let size = match rng.below(4) {
            0 => viewport(90, 70),
            1 => viewport(160, 120),
            _ => base,
        };
        let text = text_map(&nodes);
        tree.sync(items(&nodes))?;
        for node in nodes.iter().filter(|node| node.text > 0) {
            tree.mark_measured(node.id)?;
        }
        let (incremental, work) = tree.solve(size, |id, constraints| {
            Ok::<_, Infallible>(measure(id, &text, constraints))
        })?;
        assert_same(&incremental, &solve_all(&nodes, size)?, step)?;
        // The counters must describe the solve that happened: a node is never
        // both computed and reused, and reuse is only claimed when the solver
        // left the node alone.
        assert_eq!(work.computed + work.reused, nodes.len(), "step {step}");
        if !work.solver_ran {
            assert_eq!(work.computed, 0, "step {step}");
            assert_eq!(work.measured, 0, "step {step}");
        }
    }
    Ok(())
}

#[test]
fn a_paint_only_change_does_no_solver_work() -> Result<(), Box<dyn Error>> {
    let mut rng = Rng(7);
    let nodes = projection(&mut rng);
    let text = text_map(&nodes);
    let size = viewport(120, 90);
    let mut tree: LayoutTree<u16> = LayoutTree::new();
    tree.sync(items(&nodes))?;
    tree.solve(size, |id, constraints| {
        Ok::<_, Infallible>(measure(id, &text, constraints))
    })?;

    // Re-syncing the same projection at the same viewport changes nothing the
    // solver reads, so it must not run and must not measure.
    let synced = tree.sync(items(&nodes))?;
    assert_eq!(synced.inserted, 0);
    assert_eq!(synced.removed, 0);
    assert_eq!(synced.updated, 0);
    let mut measurements = 0;
    let (_, work) = tree.solve(size, |id, constraints| {
        measurements += 1;
        Ok::<_, Infallible>(measure(id, &text, constraints))
    })?;
    assert!(!work.solver_ran, "an unchanged projection must not solve");
    assert_eq!(work.computed, 0);
    assert_eq!(work.measured, 0);
    assert_eq!(measurements, 0);
    Ok(())
}

#[test]
fn a_text_change_recomputes_and_remeasures() -> Result<(), Box<dyn Error>> {
    let root = LayoutStyle::flex(Axis::Vertical);
    let label = LayoutStyle {
        size: Size::new(Dimension::Auto, Dimension::Auto),
        ..LayoutStyle::default().align_self(faceta_layout::Align::Start)
    };
    let styles = [&root, &label];
    let mut text = std::collections::HashMap::from([(1_u16, 10_u16)]);
    let projection = || {
        styles.iter().enumerate().map(|(at, style)| LayoutItem {
            id: u16::try_from(at).unwrap_or(0),
            parent: (at > 0).then_some(0),
            style,
        })
    };
    let mut tree: LayoutTree<u16> = LayoutTree::new();
    tree.sync(projection())?;
    let size = viewport(100, 50);
    let (first, _) = tree.solve(size, |id, constraints| {
        Ok::<_, Infallible>(measure(id, &text, constraints))
    })?;

    text.insert(1, 40);
    tree.mark_measured(1)?;
    let (second, work) = tree.solve(size, |id, constraints| {
        Ok::<_, Infallible>(measure(id, &text, constraints))
    })?;

    assert!(work.solver_ran);
    assert!(work.measured >= 1, "the changed leaf is measured again");
    let before = first.bounds(1).map(|bounds| bounds.size.width.get());
    let after = second.bounds(1).map(|bounds| bounds.size.width.get());
    assert_ne!(before, after, "the box follows the measured text");
    Ok(())
}
