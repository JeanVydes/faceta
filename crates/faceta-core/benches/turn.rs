//! Baseline turn costs, kept as a plain deterministic harness.
//!
//! Run with `cargo bench -p faceta-core`. Each case reports nanoseconds per
//! turn so a regression is visible without a benchmarking dependency.

use std::{
    num::NonZeroUsize,
    time::{Duration, Instant},
};

use faceta_core::{
    identity::NodeKey,
    runtime::{Application, Command, Limits, Runtime, Update},
    view::Node,
};

struct List {
    items: usize,
}

/// Parses a key, falling back to a shared static key for invalid input.
///
/// Benchmark keys are generated and valid; the fallback keeps the function
/// total without panicking.
fn segment(value: &str) -> NodeKey {
    value
        .parse()
        .unwrap_or_else(|_| NodeKey::from_static("invalid"))
}

impl Application for List {
    type State = u32;
    type Message = ();
    type Effect = ();

    fn view(&self, value: &u32) -> Vec<Node<()>> {
        // Keys must be unique among siblings, so each row and digit is keyed
        // by its position.
        let rows = (0..self.items).map(|index| {
            Node::new(segment(&format!("row-{index}"))).child(Node::new(segment("cell")))
        });
        let text = value.to_string();
        let digits = text.chars().enumerate().map(|(position, ch)| {
            Node::new(segment(&format!("digit-{position}")))
                .child(Node::new(segment(&ch.to_string())))
        });
        vec![
            Node::new(segment("list"))
                .children(rows)
                .child(Node::new(segment("value")).children(digits)),
        ]
    }

    fn update(&self, state: &mut u32, (): (), _: &mut Update<'_, (), ()>) {
        *state = state.wrapping_add(1);
    }
}

fn main() {
    for items in [16_usize, 256] {
        let app = List { items };
        let Ok(mut runtime) = Runtime::new(
            app,
            0,
            Limits {
                commands: NonZeroUsize::MIN.saturating_add(7),
                trace_events: 0,
            },
        ) else {
            println!("could not mount the runtime");
            return;
        };
        let turns = 200;
        for _ in 0..10 {
            let _ = runtime.submit(Command::Message(()));
            let _ = runtime.step(Duration::ZERO);
        }
        let start = Instant::now();
        for _ in 0..turns {
            let _ = runtime.submit(Command::Message(()));
            let _ = runtime.step(Duration::ZERO);
        }
        let elapsed = start.elapsed();
        println!(
            "{items} rows: {:?} per turn",
            elapsed / u32::try_from(turns).unwrap_or(1)
        );
    }
}
