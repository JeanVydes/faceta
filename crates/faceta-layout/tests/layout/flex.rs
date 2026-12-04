use std::{convert::Infallible, error::Error, io};

use faceta_layout::{LayoutStyle, Length, solve};

use super::fixtures::{column, fixed, item, row, viewport, zero};

fn solved<'a>(
    items: impl IntoIterator<Item = faceta_layout::LayoutItem<'a, u8>>,
    size: faceta_layout::Size<Length>,
) -> Result<faceta_layout::LayoutResult<u8>, Box<dyn Error>> {
    Ok(solve(items, size, |_, _| Ok::<_, Infallible>(zero()))?)
}

#[test]
fn stacks_children_with_gap_and_padding() -> Result<(), Box<dyn Error>> {
    let root = column().gap(Length::units(10)).padding(Length::units(5));
    let first = fixed(50, 20);
    let second = fixed(50, 20);
    let boxes = solved(
        [
            item(1, None, &root),
            item(2, Some(1), &first),
            item(3, Some(1), &second),
        ],
        viewport(200, 100),
    )?;

    let Some(first_bounds) = boxes.bounds(2) else {
        return Err(io::Error::other("missing first child").into());
    };
    let Some(second_bounds) = boxes.bounds(3) else {
        return Err(io::Error::other("missing second child").into());
    };
    assert_eq!((first_bounds.x, first_bounds.y), (5.0, 5.0));
    assert_eq!((second_bounds.x, second_bounds.y), (5.0, 35.0));
    Ok(())
}

#[test]
fn rows_distribute_free_space_by_grow() -> Result<(), Box<dyn Error>> {
    let root = row();
    let growing = LayoutStyle {
        grow: 1,
        ..fixed(40, 10)
    };
    let fixed_item = fixed(40, 10);
    let boxes = solved(
        [
            item(1, None, &root),
            item(2, Some(1), &growing),
            item(3, Some(1), &fixed_item),
        ],
        viewport(100, 20),
    )?;

    let Some(grown) = boxes.bounds(2) else {
        return Err(io::Error::other("missing growing child").into());
    };
    let Some(unchanged) = boxes.bounds(3) else {
        return Err(io::Error::other("missing fixed child").into());
    };
    assert_eq!(grown.size.width.get(), 60.0);
    assert_eq!(unchanged.x, 60.0);
    Ok(())
}

#[test]
fn rejects_duplicate_and_missing_parents() {
    let root = column();
    let child = fixed(10, 10);
    let duplicate = solve(
        [item(1, None, &root), item(1, Some(1), &child)],
        viewport(10, 10),
        |_, _| Ok::<_, Infallible>(zero()),
    );
    assert!(matches!(
        duplicate,
        Err(faceta_layout::LayoutError::DuplicateNode)
    ));
    let orphan = solve(
        [item(2, Some(1), &child), item(1, None, &root)],
        viewport(10, 10),
        |_, _| Ok::<_, Infallible>(zero()),
    );
    assert!(matches!(
        orphan,
        Err(faceta_layout::LayoutError::MissingParent)
    ));
}
