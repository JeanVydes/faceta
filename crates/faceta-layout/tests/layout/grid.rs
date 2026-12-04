use std::{convert::Infallible, error::Error, io, num::NonZeroU16};

use faceta_layout::{Grid, LayoutStyle, Length, Track, solve};

use super::fixtures::{fixed, item, viewport, zero};

#[test]
fn places_children_on_explicit_tracks() -> Result<(), Box<dyn Error>> {
    let root = LayoutStyle::grid(Grid {
        columns: vec![
            Track::Length(Length::units(100)),
            Track::Fraction(NonZeroU16::MIN),
        ],
        rows: vec![Track::Length(Length::units(50))],
    });
    let first = fixed(10, 10);
    let second = fixed(10, 10);
    let boxes = solve(
        [
            item(1, None, &root),
            item(2, Some(1), &first),
            item(3, Some(1), &second),
        ],
        viewport(300, 100),
        |_, _| Ok::<_, Infallible>(zero()),
    )?;

    let Some(first_bounds) = boxes.bounds(2) else {
        return Err(io::Error::other("missing first cell").into());
    };
    let Some(second_bounds) = boxes.bounds(3) else {
        return Err(io::Error::other("missing second cell").into());
    };
    assert_eq!(first_bounds.x, 0.0);
    // The second cell starts after the fixed first track. A fixed-size child
    // keeps its declared width, so only its origin is asserted here.
    assert_eq!(second_bounds.x, 100.0);
    Ok(())
}
