//! The psmux layout snapshot a record or a forget starts in the background,
//! against a psmux-layout stub, which needs a platform that can run one.

use crate::support::{
    SESSION, fixture, forget, pane_session, payload, record, record_file, records, snapshot_args,
};

#[test]
fn record_starts_the_snapshot_with_its_root() {
    let sandbox = fixture();

    let _ = record(&sandbox, "%3", SESSION, "default");

    assert_eq!(
        snapshot_args(&sandbox),
        Some(vec![
            "snapshot".into(),
            "--root".into(),
            records(&sandbox).display().to_string(),
        ])
    );
}

#[test]
fn forget_starts_the_snapshot() {
    let sandbox = fixture();
    let file = record_file(&sandbox, "%3");
    std::fs::write(&file, format!(r#"{{"sessionId":"{SESSION}"}}"#)).unwrap();

    let _ = forget(&sandbox, "%3", &payload(SESSION));

    assert!(snapshot_args(&sandbox).is_some());
}

#[test]
fn a_record_that_declines_to_write_starts_no_snapshot() {
    let sandbox = fixture();

    let _ = sandbox.output_with_stdin(
        &mut pane_session(&sandbox, "--record", "%3", "default", "repo"),
        br#"{"cwd":"/somewhere"}"#,
    );

    assert_eq!(snapshot_args(&sandbox), None);
}
