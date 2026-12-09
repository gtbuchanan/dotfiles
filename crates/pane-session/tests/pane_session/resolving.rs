//! `--resolve`, which `ccr` runs to find the session to resume.

use crate::support::{OTHER_SESSION, SESSION, fixture, record, resolve};

#[test]
fn a_pane_resolves_to_the_session_recorded_for_it() {
    let sandbox = fixture();
    let _ = record(&sandbox, "%3", SESSION, "default");

    assert_eq!(
        resolve(&sandbox, "%3", "default", "repo"),
        format!("{SESSION}\n")
    );
}

#[test]
fn a_pane_with_no_record_resolves_to_nothing() {
    let sandbox = fixture();

    assert_eq!(resolve(&sandbox, "%9", "default", "repo"), "");
}

#[test]
fn a_record_from_another_directory_is_rejected() {
    let sandbox = fixture();
    let _ = record(&sandbox, "%3", SESSION, "default");

    assert_eq!(resolve(&sandbox, "%3", "default", "other"), "");
}

#[test]
fn panes_sharing_an_id_on_different_servers_stay_separate() {
    let sandbox = fixture();
    let _ = record(&sandbox, "%1", SESSION, "default");

    assert_eq!(resolve(&sandbox, "%1", "other", "repo"), "");
}

#[test]
fn the_second_session_in_a_pane_replaces_the_first() {
    let sandbox = fixture();
    let _ = record(&sandbox, "%3", SESSION, "default");

    let _ = record(&sandbox, "%3", OTHER_SESSION, "default");

    assert_eq!(
        resolve(&sandbox, "%3", "default", "repo"),
        format!("{OTHER_SESSION}\n")
    );
}
