//! Isolates text shaping from layout so each cost is attributable.
//!
//! Run with `cargo bench -p faceta-desktop --bench shape`.

use std::time::Instant;

use faceta::{layout::Length, style::TextStyle};
use faceta_desktop::shape;

fn measure(label: &str, runs: u32, mut body: impl FnMut()) {
    let start = Instant::now();
    for _ in 0..runs {
        body();
    }
    println!("{label}: {:?} per run", start.elapsed() / runs.max(1));
}

fn main() {
    let style = TextStyle::new().size(Length::units(14));
    let width = Length::units(200);
    measure("shape 10 chars", 200, || {
        let _ = shape("hello worl", &style, width);
    });
    measure("shape 1000 chars", 50, || {
        let text = "a".repeat(1000);
        let _ = shape(&text, &style, width);
    });
}
