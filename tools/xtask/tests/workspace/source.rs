use super::{REVIEW_THRESHOLD, parse};

#[test]
fn an_empty_budget_lists_no_exception() {
    assert_eq!(REVIEW_THRESHOLD, 300);
    let limits = parse("");
    assert!(limits.is_empty());
}

#[test]
fn comments_and_blank_lines_are_not_budgets() {
    let limits = parse("# a comment\n\ncrates/a/src/x.rs = 320\n");
    assert_eq!(limits.get("crates/a/src/x.rs"), Some(&320));
    assert_eq!(limits.len(), 1);
}

#[test]
fn a_recorded_limit_is_a_ceiling() {
    let limits = parse("crates/a/src/x.rs = 320\n");
    assert!(
        limits
            .get("crates/a/src/x.rs")
            .is_some_and(|limit| *limit >= 320)
    );
    assert!(
        limits
            .get("crates/a/src/x.rs")
            .is_some_and(|limit| *limit < 321)
    );
}
