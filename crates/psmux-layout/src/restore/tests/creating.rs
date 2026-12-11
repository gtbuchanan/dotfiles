//! Creating the sessions, windows and panes a layout holds, laid out and
//! selected as saved.

use super::{CREATED, Psmux, main_session, one_pane, pane, restored, window};

#[test]
fn creates_a_missing_session_at_its_first_panes_directory() {
    let server = restored(Psmux::empty(), &one_pane("editor", None));
    assert_eq!(
        server.called(&[
            "new-session",
            "-d",
            "-s",
            "main",
            "-n",
            "editor",
            "-c",
            "/repo",
            "-P",
            "-F",
            CREATED,
        ]),
        1
    );
}

#[test]
fn splits_one_pane_per_extra_pane_at_its_own_directory() {
    let saved = main_session(vec![window(
        "one",
        "L",
        true,
        vec![pane("/repo", None), pane("/repo/sub", None)],
    )]);
    let server = restored(Psmux::empty(), &saved);
    assert_eq!(
        server.called(&[
            "split-window",
            "-t",
            "main:30",
            "-c",
            "/repo/sub",
            "-P",
            "-F",
            "#{pane_index}",
        ]),
        1
    );
}

#[test]
fn applies_the_saved_layout_string() {
    let saved = main_session(vec![window(
        "one",
        "a1b2,80x24,0,0,1",
        true,
        vec![pane("/repo", None), pane("/repo", None)],
    )]);
    let server = restored(Psmux::empty(), &saved);
    assert_eq!(
        server.called(&["select-layout", "-t", "main:30", "a1b2,80x24,0,0,1"]),
        1
    );
}

#[test]
fn skips_the_layout_string_for_a_window_of_one_pane() {
    let server = restored(Psmux::empty(), &one_pane("one", None));
    assert_eq!(server.ran("select-layout"), 0);
}

#[test]
fn applies_a_later_windows_own_layout() {
    let saved = main_session(vec![
        window("one", "L1", true, vec![pane("/repo", None)]),
        window(
            "two",
            "L2",
            false,
            vec![pane("/repo/other", None), pane("/repo/other", None)],
        ),
    ]);
    let server = restored(Psmux::empty(), &saved);
    assert_eq!(server.called(&["select-layout", "-t", "main:31", "L2"]), 1);
}

#[test]
fn selects_the_window_that_was_active_when_saved() {
    let saved = main_session(vec![
        window("one", "L1", false, vec![pane("/repo", None)]),
        window("two", "L2", true, vec![pane("/repo/other", None)]),
    ]);
    let server = restored(Psmux::empty(), &saved);
    assert_eq!(server.called(&["select-window", "-t", "main:31"]), 1);
}

#[test]
fn leaves_the_selection_alone_when_no_window_was_active() {
    let saved = main_session(vec![
        window("one", "L1", false, vec![pane("/repo", None)]),
        window("two", "L2", false, vec![pane("/repo/other", None)]),
    ]);
    let server = restored(Psmux::empty(), &saved);
    assert_eq!(server.ran("select-window"), 0);
}
