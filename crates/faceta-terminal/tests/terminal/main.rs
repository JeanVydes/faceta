//! Terminal cells, capability degradation, input decoding, and output diffs.

use faceta_core::input::{Direction, Key};
use faceta_style::Color;
use faceta_terminal::{Capabilities, Cells, TerminalKey, decode, diff, resolve};

#[test]
fn wide_graphemes_take_two_cells() {
    let mut cells = Cells::new(6, 1);
    let consumed = cells.write(0, 0, "漢a");
    assert_eq!(consumed, 3);
    assert_eq!(cells.get(0, 0).map(|cell| cell.text.as_str()), Some("漢"));
    assert!(cells.get(1, 0).is_some_and(|cell| cell.continuation));
    assert_eq!(cells.get(2, 0).map(|cell| cell.text.as_str()), Some("a"));
    assert_eq!(cells.lines(), vec!["漢a".to_owned()]);
}

#[test]
fn combining_marks_attach_to_the_previous_cell() {
    let mut cells = Cells::new(4, 1);
    cells.write(0, 0, "e\u{301}x");
    assert_eq!(
        cells.get(0, 0).map(|cell| cell.text.as_str()),
        Some("e\u{301}")
    );
    assert_eq!(cells.get(1, 0).map(|cell| cell.text.as_str()), Some("x"));
}

#[test]
fn text_is_clipped_at_the_right_edge() {
    let mut cells = Cells::new(3, 1);
    cells.write(0, 0, "abcdef");
    assert_eq!(cells.lines(), vec!["abc".to_owned()]);
    // A wide grapheme that does not fit is dropped rather than split.
    let mut narrow = Cells::new(1, 1);
    narrow.write(0, 0, "漢");
    assert_eq!(narrow.get(0, 0).map(|cell| cell.text.as_str()), Some(""));
}

#[test]
fn background_fill_covers_a_rectangle() {
    let mut cells = Cells::new(4, 2);
    cells.fill(1, 0, 2, 2, Color::rgb(1, 2, 3));
    assert_eq!(cells.get(0, 0).and_then(|cell| cell.background), None);
    assert_eq!(
        cells.get(1, 1).and_then(|cell| cell.background),
        Some(Color::rgb(1, 2, 3))
    );
    assert_eq!(
        cells.get(2, 1).and_then(|cell| cell.background),
        Some(Color::rgb(1, 2, 3))
    );
}

#[test]
fn style_degrades_by_capability() {
    let color = Some(Color::rgb(200, 10, 10));
    let plain = resolve(color, color, true, true, true, Capabilities::PLAIN);
    assert_eq!(plain.foreground, None);
    assert_eq!(plain.background, None);
    assert!(!plain.bold);

    let basic = resolve(
        color,
        color,
        true,
        true,
        true,
        Capabilities {
            ansi_16: true,
            bold: true,
            ..Capabilities::PLAIN
        },
    );
    assert_eq!(basic.foreground, Some(Color::rgb(255, 0, 0)));
    assert!(basic.bold);

    // Without the attribute the terminal drops it instead of emitting it.
    let no_bold = resolve(
        color,
        color,
        true,
        false,
        false,
        Capabilities {
            ansi_16: true,
            ..Capabilities::PLAIN
        },
    );
    assert!(!no_bold.bold);

    let full = resolve(color, color, true, true, true, Capabilities::FULL);
    assert_eq!(full.foreground, color);
    assert!(full.underline && full.reverse);
}

#[test]
fn input_sequences_decode_to_portable_keys() {
    assert_eq!(
        decode("\u{1b}[A"),
        TerminalKey::Key {
            key: Key::Arrow(Direction::Backward),
            modifiers: faceta_core::input::Modifiers::default()
        }
    );
    assert!(matches!(
        decode("\u{1b}[Z"),
        TerminalKey::Key { key: Key::Tab, modifiers } if modifiers.shift
    ));
    assert!(matches!(
        decode("ñ"),
        TerminalKey::Key {
            key: Key::Character('ñ'),
            ..
        }
    ));
    assert_eq!(decode("\u{1b}[999~"), TerminalKey::Unknown);
}

#[test]
fn diff_reports_only_changed_rows() {
    let mut before = Cells::new(5, 3);
    before.write(0, 1, "hello");
    let mut after = before.clone();
    after.write(1, 1, "E");
    after.write(0, 2, "new");

    let changed = diff(&before, &after);
    assert_eq!(changed.rows.len(), 2);
    let row_one = changed.rows.iter().find(|row| row.row == 1);
    assert!(matches!(row_one, Some(row) if row.start == 1 && row.end == 1 && row.text == "E"));
    // Row 1 changes one cell; row 2 changes three columns.
    assert_eq!(changed.changed_cells(), 4);

    assert!(diff(&after, &after).is_empty());
}

#[test]
fn ansi_output_is_proportional_to_the_diff() {
    use faceta_terminal::{Capabilities, Cells, diff, encode};

    let blank = Cells::new(10, 2);
    let mut next = blank.clone();
    next.write(0, 0, "hi");

    let changed = diff(&blank, &next);
    let encoded = encode(&next, &changed, Capabilities::FULL);
    // One cursor move plus the two changed cells, no full-screen redraw.
    assert!(encoded.starts_with("\u{1b}[1;1H"));
    assert!(encoded.contains("hi"));
    assert_eq!(encoded.matches("\u{1b}[1;1H").count(), 1);

    let unchanged = encode(&next, &diff(&next, &next), Capabilities::FULL);
    assert!(unchanged.is_empty());
}

#[test]
fn background_colors_are_emitted_only_when_supported() {
    use faceta_style::Color;
    use faceta_terminal::{Capabilities, Cell, Cells, diff, encode};

    let blank = Cells::new(2, 1);
    let mut next = blank.clone();
    next.set(0, 0, Cell::new("x").on(Color::rgb(1, 2, 3)));
    let changed = diff(&blank, &next);
    let full = encode(&next, &changed, Capabilities::FULL);
    assert!(full.contains("48;2;1;2;3"));
    let plain = encode(&next, &changed, Capabilities::PLAIN);
    assert!(!plain.contains("48;2;"));
}

#[test]
fn bold_cells_are_emitted_only_when_supported() {
    use faceta_terminal::{Capabilities, Cell, Cells, diff, encode};

    let blank = Cells::new(2, 1);
    let mut next = blank.clone();
    next.set(0, 0, Cell::new("x").bold());
    let changed = diff(&blank, &next);
    let full = encode(&next, &changed, Capabilities::FULL);
    assert!(full.contains("\u{1b}[1m"));
    let plain = encode(&next, &changed, Capabilities::PLAIN);
    assert!(!plain.contains("\u{1b}[1m"));
}
