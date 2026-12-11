//! Adopting the placeholder session psmux creates at boot, and leaving any
//! other existing session alone.

use super::{CREATED, ID, Psmux, main_session, one_pane, pane, restored, window};

#[test]
fn adopts_the_placeholder_session_psmux_creates_at_boot() {
    let server = restored(Psmux::with_placeholder(), &one_pane("editor", None));
    assert_eq!(server.ran("new-session"), 0);
}

#[test]
fn names_the_adopted_window_as_saved() {
    let server = restored(Psmux::with_placeholder(), &one_pane("editor", None));
    assert_eq!(
        server.called(&["rename-window", "-t", "main:7", "editor"]),
        1
    );
}

#[test]
fn moves_the_adopted_panes_shell_to_its_saved_directory() {
    let server = restored(Psmux::with_placeholder(), &one_pane("one", None));
    assert_eq!(
        server.called(&["send-keys", "-t", "main:7.33", "cd '/repo'", "Enter"]),
        1
    );
}

#[test]
fn resumes_the_adopted_pane_in_its_saved_directory() {
    let server = restored(Psmux::with_placeholder(), &one_pane("one", Some(ID)));
    let keys = format!("cd '/repo'; claude --resume {ID}");
    assert_eq!(
        server.called(&["send-keys", "-t", "main:7.33", &keys, "Enter"]),
        1
    );
}

#[test]
fn quotes_a_quote_in_the_adopted_panes_directory() {
    let saved = main_session(vec![window("one", "L", true, vec![pane("/it's", None)])]);
    let server = restored(Psmux::with_placeholder(), &saved);
    assert_eq!(
        server.called(&["send-keys", "-t", "main:7.33", "cd '/it''s'", "Enter"]),
        1
    );
}

#[test]
fn adds_the_remaining_saved_windows_to_the_adopted_session() {
    let saved = main_session(vec![
        window("one", "L1", true, vec![pane("/repo", None)]),
        window("two", "L2", false, vec![pane("/repo/other", None)]),
    ]);
    let server = restored(Psmux::with_placeholder(), &saved);
    assert_eq!(
        server.called(&[
            "new-window",
            "-t",
            "main",
            "-n",
            "two",
            "-c",
            "/repo/other",
            "-P",
            "-F",
            CREATED,
        ]),
        1
    );
}

#[test]
fn adopts_the_placeholder_once_its_profile_finishes() {
    let psmux = Psmux {
        first_look: Some("mise"),
        ..Psmux::with_placeholder()
    };
    let server = restored(psmux, &one_pane("editor", None));
    assert_eq!(
        server.called(&["rename-window", "-t", "main:7", "editor"]),
        1
    );
}

#[test]
fn leaves_a_session_that_holds_more_than_a_placeholder_alone() {
    let server = restored(
        Psmux::running(vec!["pwsh", "pwsh"]),
        &one_pane("one", Some(ID)),
    );
    assert_eq!(
        server.ran("rename-window") + server.ran("split-window") + server.ran("send-keys"),
        0
    );
}

#[test]
fn leaves_a_lone_pane_running_something_other_than_a_shell_alone() {
    let server = restored(Psmux::running(vec!["claude"]), &one_pane("one", Some(ID)));
    assert_eq!(server.ran("send-keys"), 0);
}

#[test]
fn leaves_a_lone_pane_running_a_shell_other_than_the_default_alone() {
    let server = restored(Psmux::running(vec!["bash"]), &one_pane("one", None));
    assert_eq!(server.ran("send-keys"), 0);
}
