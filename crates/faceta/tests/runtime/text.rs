//! Portable text editing: Unicode boundaries, history, and composition.

use faceta::core::text::{Document, Edit, EditError, Editor, Preedit, PreeditError};

#[test]
fn edits_respect_multibyte_boundaries() {
    let mut editor = Editor::new(Document::new("aé漢"));
    editor.apply(Edit::End).ok();
    editor.apply(Edit::Backspace).ok();
    assert_eq!(editor.document().text(), "aé");
    editor.apply(Edit::Backspace).ok();
    assert_eq!(editor.document().text(), "a");
}

#[test]
fn rejects_offsets_inside_a_character() {
    let mut document = Document::new("é");
    assert!(document.move_caret(1).is_err());
    assert!(document.select(1..2).is_err());
    assert!(document.move_caret(2).is_ok());
}

#[test]
fn selection_is_replaced_by_insertion() {
    let mut document = Document::new("hello world");
    document.select(0..5).ok();
    let mut editor = Editor::new(document);
    editor.apply(Edit::Insert('H')).ok();
    assert_eq!(editor.document().text(), "H world");
    assert_eq!(editor.document().selection().focus(), 1);
}

#[test]
fn undo_and_redo_walk_the_history() {
    let mut editor = Editor::new(Document::new(""));
    for ch in ['a', 'b', 'c'] {
        editor.apply(Edit::Insert(ch)).ok();
    }
    assert_eq!(editor.document().text(), "abc");
    editor.apply(Edit::Undo).ok();
    editor.apply(Edit::Undo).ok();
    assert_eq!(editor.document().text(), "a");
    editor.apply(Edit::Redo).ok();
    assert_eq!(editor.document().text(), "ab");
    assert_eq!(editor.apply(Edit::Redo).ok(), Some(()));
    assert_eq!(editor.apply(Edit::Redo), Err(EditError::NothingToRedo));
}

#[test]
fn read_only_rejects_mutations_but_allows_navigation() {
    let mut editor = Editor::new(Document::new("abc"));
    editor.set_read_only(true);
    assert_eq!(editor.apply(Edit::Insert('x')), Err(EditError::ReadOnly));
    assert_eq!(editor.apply(Edit::End).ok(), Some(()));
    assert_eq!(editor.apply(Edit::Home).ok(), Some(()));
}

#[test]
fn preedit_keeps_confirmed_text_until_commit() {
    let mut document = Document::new("ab");
    document.select(1..2).ok();
    let mut preedit = Preedit::start(&document, 7);
    preedit.update("と");
    assert_eq!(document.text(), "ab");
    preedit.commit(&mut document).ok();
    assert_eq!(document.text(), "aと");
}

#[test]
fn preedit_cancel_preserves_the_confirmed_document() {
    let document = Document::new("keep");
    let mut preedit = Preedit::start(&document, 1);
    preedit.update("discard");
    preedit.cancel();
    assert_eq!(document.text(), "keep");
    assert_eq!(document.revision(), 0);
}

#[test]
fn stale_preedit_after_external_replacement_is_rejected() {
    let mut document = Document::new("hello");
    document.select(1..4).ok();
    let preedit = Preedit::start(&document, 2);
    document.replace_all("x");
    assert_eq!(preedit.commit(&mut document), Err(PreeditError::StaleRange));
}
