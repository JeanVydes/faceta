//! Text field policy: validation, masking, placeholder, clipboard, multiline.

use faceta::core::text::{Document, Edit, Editor, Field, FieldError, FieldOptions};

fn single_line() -> FieldOptions {
    FieldOptions::default()
}

#[test]
fn placeholder_shows_only_while_empty() {
    let mut field = Field::new(FieldOptions {
        placeholder: "Search".to_owned(),
        ..single_line()
    });
    assert_eq!(field.display(), "Search");
    assert!(field.is_placeholder());
    field.apply(Edit::Insert('a')).ok();
    assert_eq!(field.display(), "a");
    assert!(!field.is_placeholder());
}

#[test]
fn sensitive_values_are_masked_one_bullet_per_character() {
    let field = Field::with_value(
        "hëllo",
        FieldOptions {
            sensitive: true,
            ..single_line()
        },
    );
    assert_eq!(field.value(), "hëllo");
    assert_eq!(field.display(), "\u{2022}".repeat(5));
}

#[test]
fn length_limit_rejects_and_rolls_back() {
    let mut field = Field::new(FieldOptions {
        max_chars: Some(3),
        ..single_line()
    });
    for ch in ['a', 'b', 'c'] {
        assert_eq!(field.apply(Edit::Insert(ch)), Ok(()));
    }
    assert_eq!(field.apply(Edit::Insert('d')), Err(FieldError::TooLong));
    // The rejected edit is rolled back: the value is unchanged.
    assert_eq!(field.value(), "abc");
    assert_eq!(field.error(), None);
}

#[test]
fn single_line_rejects_newlines_but_multiline_accepts_them() {
    let mut single = Field::new(single_line());
    assert_eq!(single.paste("a\nb"), Err(FieldError::NotMultiline));
    assert_eq!(single.value(), "");

    let mut multi = Field::new(FieldOptions {
        multiline: true,
        ..single_line()
    });
    assert_eq!(multi.paste("a\nb"), Ok(()));
    assert_eq!(multi.value(), "a\nb");
}

#[test]
fn copy_cut_and_paste_round_trip() {
    let mut field = Field::with_value("hello world", single_line());
    field.apply(Edit::Home).ok();
    for _ in 0..5 {
        field.apply(Edit::Right).ok();
    }
    // A caret deletes one character; a selection deletes the whole range.
    let cut = field.cut();
    assert_eq!(cut, "");
    assert_eq!(field.value(), "helloworld");
    field.paste(" ").ok();
    assert_eq!(field.value(), "hello world");

    field.set_value("abc");
    field.apply(Edit::Home).ok();
    field.apply(Edit::Right).ok();
    assert_eq!(field.paste("XY"), Ok(()));
    assert_eq!(field.value(), "aXYbc");
}

#[test]
fn controlled_updates_replace_the_value() {
    let mut field = Field::new(single_line());
    field.set_value("external");
    assert_eq!(field.value(), "external");
    assert_eq!(field.caret(), "external".len());
}

#[test]
fn external_errors_are_kept_until_cleared() {
    let mut field = Field::new(single_line());
    field.set_error(Some("required".to_owned()));
    assert_eq!(field.error(), Some("required"));
    field.set_error(None);
    assert_eq!(field.error(), None);
}

#[test]
fn caret_navigation_stays_on_boundaries() {
    let mut field = Field::with_value("aé漢", single_line());
    field.apply(Edit::End).ok();
    assert_eq!(field.caret(), 6);
    field.apply(Edit::Left).ok();
    assert_eq!(field.caret(), 3);
    field.apply(Edit::Left).ok();
    assert_eq!(field.caret(), 1);
    field.apply(Edit::Home).ok();
    assert_eq!(field.caret(), 0);
}

#[test]
fn the_underlying_document_is_the_source_of_truth() {
    let mut editor = Editor::new(Document::new("x"));
    editor.apply(Edit::Insert('y')).ok();
    assert_eq!(editor.document().text(), "yx");
    assert_eq!(editor.document().revision(), 1);
}
