//! `--forget`, which `SessionEnd` runs to drop the record of a session that
//! ended.

use crate::support::{
    OTHER_SESSION, SESSION, files, fixture, forget, payload, record, record_file, records, resolve,
};
use std::path::PathBuf;

#[test]
fn removes_the_session_it_names() {
    let sandbox = fixture();
    let _ = record(&sandbox, "%3", SESSION, "default");

    let _ = forget(&sandbox, "%3", &payload(SESSION));

    assert_eq!(files(&records(&sandbox)), Vec::<PathBuf>::new());
}

/* A SessionEnd hook can arrive after the pane has already started another
 * session, which then owns the record. */
#[test]
fn leaves_a_record_from_a_newer_session() {
    let sandbox = fixture();
    let _ = record(&sandbox, "%3", SESSION, "default");
    let _ = record(&sandbox, "%3", OTHER_SESSION, "default");

    let _ = forget(&sandbox, "%3", &payload(SESSION));

    assert_eq!(
        resolve(&sandbox, "%3", "default", "repo"),
        format!("{OTHER_SESSION}\n")
    );
}

#[test]
fn with_no_record_is_a_noop() {
    let sandbox = fixture();

    let output = forget(&sandbox, "%9", &payload(SESSION));

    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn without_a_session_id_leaves_the_record() {
    let sandbox = fixture();
    let _ = record(&sandbox, "%3", SESSION, "default");

    let _ = forget(&sandbox, "%3", "{}");

    assert_eq!(
        resolve(&sandbox, "%3", "default", "repo"),
        format!("{SESSION}\n")
    );
}

/* An empty payload and a record with no sessionId must not match as two
 * empty ids. */
#[test]
fn without_a_session_id_does_not_clear_a_corrupt_record() {
    let sandbox = fixture();
    let file = record_file(&sandbox, "%3");
    std::fs::write(&file, r#"{"paneId":"%3"}"#).unwrap();

    let _ = forget(&sandbox, "%3", "{}");

    assert!(file.exists());
}
