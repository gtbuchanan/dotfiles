//! The cost segment, and a render's quiet stderr.

use crate::support::{CAP, SEP, payload, render, run, visible};
use gtbuchanan_test_utils::Sandbox;

#[test]
fn cost_is_rendered_when_asked_for() {
    let sandbox = Sandbox::new();

    assert!(visible(&render(&sandbox, Some(1.234), &["--cost"])).contains("$1.23"));
}

#[test]
fn cost_rounds_rather_than_truncates() {
    let sandbox = Sandbox::new();

    assert!(visible(&render(&sandbox, Some(0.126), &["--cost"])).contains("$0.13"));
}

// Zero is a real answer: the session has not reached the API yet.
#[test]
fn a_session_that_has_spent_nothing_still_shows_a_figure() {
    let sandbox = Sandbox::new();

    assert!(visible(&render(&sandbox, Some(0.0), &["--cost"])).contains("$0.00"));
}

#[test]
fn a_missing_cost_field_reads_as_zero() {
    let sandbox = Sandbox::new();

    assert!(visible(&render(&sandbox, None, &["--cost"])).contains("$0.00"));
}

#[test]
fn cost_is_absent_unless_asked_for() {
    let sandbox = Sandbox::new();

    let line = visible(&render(&sandbox, Some(1.234), &[]));

    assert!(!line.contains('$'), "{line}");
}

// The flag cannot reorder or recolour what comes before the cost segment.
#[test]
fn the_flag_only_appends() {
    let sandbox = Sandbox::new();

    let without = visible(&render(&sandbox, Some(1.234), &[]));
    let with = visible(&render(&sandbox, Some(1.234), &["--cost"]));

    let expected = format!(
        "{}{SEP} $1.23 {CAP}\n",
        without.trim_end_matches('\n').trim_end_matches(CAP),
    );
    assert_eq!(with, expected);
}

#[test]
fn the_statusline_writes_nothing_to_stderr() {
    let sandbox = Sandbox::new();
    let dir = sandbox.root().join("plain");
    std::fs::create_dir_all(&dir).unwrap();
    let input = payload(Some(1.234), &dir.display().to_string());

    assert_eq!(run(&sandbox, &dir, &input, &["--cost"]).1, "");
    assert_eq!(run(&sandbox, &dir, &input, &[]).1, "");
}
