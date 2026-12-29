//! The sweep each `--record` makes of records past the retention window.

use crate::support::{OTHER_SESSION, SESSION, fixture, record, record_file, resolve};
use gtbuchanan_test_utils::Sandbox;

fn plant_aged_record(sandbox: &Sandbox, pane: &str, epoch: u64) {
    let cwd = sandbox.root().join("repo");
    std::fs::write(
        record_file(sandbox, pane),
        format!(
            r#"{{"cwd":"{}","paneId":"{pane}","sessionId":"aged-out","recordedEpoch":{epoch}}}"#,
            cwd.display()
        ),
    )
    .unwrap();
}

#[test]
fn a_record_far_past_the_retention_window_is_pruned_on_the_next_write() {
    let sandbox = fixture();
    plant_aged_record(&sandbox, "%3", 1);

    let _ = record(&sandbox, "%4", SESSION, "default");

    assert!(!record_file(&sandbox, "%3").exists());
}

#[test]
fn a_record_within_the_retention_window_survives_a_sweep() {
    let sandbox = fixture();
    let _ = record(&sandbox, "%3", SESSION, "default");

    let _ = record(&sandbox, "%4", OTHER_SESSION, "default");

    assert_eq!(
        resolve(&sandbox, "%3", "default", "repo"),
        format!("{SESSION}\n")
    );
}
