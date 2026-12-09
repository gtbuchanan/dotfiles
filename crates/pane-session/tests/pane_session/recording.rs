//! `--record`, which `SessionStart` runs to pair the pane with its session.

use crate::support::{
    OTHER_SESSION, SESSION, files, fixture, pane_session, payload, read_json, record, record_file,
    records, socket, with_home,
};
use std::path::PathBuf;
use std::process::Command;

#[test]
fn a_record_carries_the_session_id() {
    let sandbox = fixture();

    let _ = record(&sandbox, "%3", SESSION, "default");

    assert_eq!(
        read_json(&record_file(&sandbox, "%3"))["sessionId"],
        SESSION
    );
}

#[test]
fn a_record_carries_the_pane_id() {
    let sandbox = fixture();

    let _ = record(&sandbox, "%3", SESSION, "default");

    assert_eq!(read_json(&record_file(&sandbox, "%3"))["paneId"], "%3");
}

#[test]
fn a_record_carries_the_panes_directory() {
    let sandbox = fixture();

    let _ = record(&sandbox, "%3", SESSION, "default");

    let cwd = read_json(&record_file(&sandbox, "%3"))["cwd"]
        .as_str()
        .map(PathBuf::from);
    assert_eq!(
        cwd.and_then(|cwd| cwd.canonicalize().ok()),
        sandbox.root().join("repo").canonicalize().ok()
    );
}

#[test]
fn a_record_carries_the_time_it_was_written() {
    let sandbox = fixture();
    let before = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();

    let _ = record(&sandbox, "%3", SESSION, "default");

    let epoch = read_json(&record_file(&sandbox, "%3"))["recordedEpoch"].as_u64();
    assert!(epoch.is_some_and(|epoch| epoch >= before), "{epoch:?}");
}

#[test]
fn records_under_claudes_panes_by_default() {
    let sandbox = fixture();
    let mut command = Command::new(env!("CARGO_BIN_EXE_pane-session"));
    command
        .args(["claude", "--record"])
        .current_dir(sandbox.root().join("repo"))
        .env("TMUX_PANE", "%3")
        .env("TMUX", socket("default"));
    with_home(&mut command, &sandbox);

    let _ = sandbox.output_with_stdin(&mut command, payload(SESSION).as_bytes());

    assert!(sandbox.exists("home/.claude/panes/default-_3.json"));
}

#[test]
fn each_pane_keeps_its_own_record() {
    let sandbox = fixture();

    let _ = record(&sandbox, "%3", SESSION, "default");
    let _ = record(&sandbox, "%4", OTHER_SESSION, "default");

    assert_eq!(files(&records(&sandbox)).len(), 2);
}

#[test]
fn a_shell_outside_a_multiplexer_records_nothing() {
    let sandbox = fixture();

    let _ = sandbox.output_with_stdin(
        pane_session(&sandbox, "--record", "", "default", "repo")
            .env("TMUX_PANE", "")
            .env("TMUX", ""),
        payload(SESSION).as_bytes(),
    );

    assert_eq!(files(&records(&sandbox)), Vec::<PathBuf>::new());
}

#[test]
fn a_payload_without_a_session_id_records_nothing() {
    let sandbox = fixture();

    let _ = sandbox.output_with_stdin(
        &mut pane_session(&sandbox, "--record", "%3", "default", "repo"),
        br#"{"cwd":"/somewhere"}"#,
    );

    assert_eq!(files(&records(&sandbox)), Vec::<PathBuf>::new());
}

#[test]
fn exits_cleanly_without_a_session_id() {
    let sandbox = fixture();

    let output = sandbox.output_with_stdin(
        &mut pane_session(&sandbox, "--record", "%3", "default", "repo"),
        b"not json",
    );

    assert_eq!(output.status.code(), Some(0));
}
