//! Layout and composition cost, kept as a plain deterministic harness.
//!
//! Run with `cargo bench -p faceta-desktop --bench layout`. Each case reports
//! the mean cost per operation so a regression is visible without a
//! benchmarking dependency. Numbers depend on the machine; see
//! `docs/performance.md` for the recorded run.

use std::{
    num::NonZeroUsize,
    time::{Duration, Instant},
};

use faceta::{
    core::{
        identity::NodeKey,
        runtime::{Application, Command, Limits, Runtime, Update},
        view::{Node, SemanticRole, Semantics},
    },
    layout::{Axis, Dimension, LayoutStyle, Length, Size},
};
use faceta_desktop::{LayoutCache, layout};
use faceta_render::{compose, paint_boxes};

struct Rows {
    count: usize,
}

impl Application for Rows {
    type State = u32;
    type Message = ();
    type Effect = ();

    fn view(&self, value: &u32) -> Vec<Node<()>> {
        let rows = (0..self.count).map(|index| {
            let key: NodeKey = format!("row-{index}")
                .parse()
                .unwrap_or_else(|_| NodeKey::from_static("row"));
            Node::new(key)
                .layout(LayoutStyle {
                    size: Size::new(
                        Dimension::Length(Length::units(40)),
                        Dimension::Length(Length::units(20)),
                    ),
                    ..LayoutStyle::default()
                })
                .semantics(Semantics::new(
                    SemanticRole::new("bench", "row"),
                    format!("row {index} at {value}"),
                ))
        });
        vec![
            Node::new(NodeKey::from_static("column"))
                .layout(LayoutStyle::flex(Axis::Vertical))
                .children(rows),
        ]
    }

    fn update(&self, state: &mut u32, (): (), _: &mut Update<'_, (), ()>) {
        *state = state.wrapping_add(1);
    }
}

fn measure<T>(label: &str, runs: u32, mut body: impl FnMut() -> T) {
    let start = Instant::now();
    for _ in 0..runs {
        let _ = body();
    }
    let elapsed = start.elapsed();
    println!("{label}: {:?} per run ({runs} runs)", elapsed / runs.max(1));
}

fn main() {
    for count in [32_usize, 256] {
        let Ok(mut runtime) = Runtime::new(
            Rows { count },
            0,
            Limits {
                commands: NonZeroUsize::MIN.saturating_add(3),
                trace_events: 0,
            },
        ) else {
            println!("could not mount the runtime");
            return;
        };
        let viewport = Size::new(Length::units(800), Length::units(600));
        let mut cache = LayoutCache::new();
        let Ok((first, _)) = cache.solve(&runtime.snapshot(), viewport) else {
            println!("layout failed");
            return;
        };
        measure(&format!("{count} rows: full layout"), 50, || {
            layout(&runtime.snapshot(), viewport)
        });

        let mut frame = faceta_render::full(paint_boxes(&runtime.snapshot(), &first));
        // Ten state changes edit the text of every row, so each one dirties the
        // leaves that measure it and their ancestors.
        for _ in 0..10 {
            let _ = runtime.submit(Command::Message(()));
            let _ = runtime.step(Duration::ZERO);
        }
        let after = cache.solve(&runtime.snapshot(), viewport);
        let Ok((after, work)) = after else {
            println!("layout failed");
            return;
        };
        println!(
            "{count} rows: computed {} reused {} measured {} after ten text edits",
            work.computed, work.reused, work.measured
        );
        measure(&format!("{count} rows: cached solve"), 50, || {
            cache.solve(&runtime.snapshot(), viewport)
        });
        let mut repeat_solves = 0_usize;
        measure(&format!("{count} rows: repeat solve"), 50, || {
            if let Ok((_, work)) = cache.solve(&runtime.snapshot(), viewport)
                && work.solver_ran
            {
                repeat_solves = repeat_solves.saturating_add(1);
            }
        });
        println!("{count} rows: {repeat_solves}/50 repeat solves ran the solver");
        measure(&format!("{count} rows: compose"), 50, || {
            frame = compose(&frame, &paint_boxes(&runtime.snapshot(), &after));
            frame.work.invalidated
        });
    }
}
