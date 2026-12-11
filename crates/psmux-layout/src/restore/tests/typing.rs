//! Typing each pane's resume line once its prompt is drawn, at the pane
//! psmux reported.

use super::{ID, Psmux, main_session, one_pane, pane, restored, window};

#[test]
fn resumes_a_pane_at_the_index_psmux_reported() {
    let saved = main_session(vec![window(
        "one",
        "L",
        true,
        vec![pane("/repo", None), pane("/repo", Some(ID))],
    )]);
    let server = restored(Psmux::empty(), &saved);
    let keys = format!("claude --resume {ID}");
    assert_eq!(
        server.called(&["send-keys", "-t", "main:30.32", &keys, "Enter"]),
        1
    );
}

#[test]
fn ignores_the_saved_indices() {
    let mut late = pane("/repo/other", Some(ID));
    late.index = 7;
    let mut second = window("two", "L2", false, vec![pane("/repo/other", None), late]);
    second.index = 5;
    let saved = main_session(vec![
        window("one", "L1", true, vec![pane("/repo", None)]),
        second,
    ]);
    let server = restored(Psmux::empty(), &saved);
    let keys = format!("claude --resume {ID}");
    assert_eq!(
        server.called(&["send-keys", "-t", "main:31.32", &keys, "Enter"]),
        1
    );
}

#[test]
fn types_nothing_into_a_pane_whose_prompt_never_appears() {
    let psmux = Psmux {
        cursor: 0,
        ..Psmux::empty()
    };
    let server = restored(psmux, &one_pane("one", Some(ID)));
    assert_eq!(server.ran("send-keys"), 0);
}

#[test]
fn types_nothing_into_a_pane_with_no_recorded_session() {
    let server = restored(Psmux::empty(), &one_pane("one", None));
    assert_eq!(server.ran("send-keys"), 0);
}
