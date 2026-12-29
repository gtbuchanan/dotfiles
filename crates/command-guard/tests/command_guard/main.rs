//! Runs the built guard as an agent's hook does: a tool-call payload on
//! stdin, a decision or silence on stdout.

use gtbuchanan_test_utils::Sandbox;
use std::process::{Command, Output};

fn payload(command: &str) -> String {
    let command = serde_json::to_string(command).unwrap();
    format!(
        r#"{{"session_id":"t","hook_event_name":"PreToolUse","tool_name":"Bash","tool_input":{{"command":{command},"description":"run a command"}}}}"#
    )
}

fn guard(args: &[&str], stdin: &str) -> Output {
    Sandbox::new().output_with_stdin(
        Command::new(env!("CARGO_BIN_EXE_deny-unsafe-commands")).args(args),
        stdin.as_bytes(),
    )
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

#[test]
fn a_refused_command_prints_a_deny() {
    let output = guard(&["claude"], &payload("sops-age-key identity"));
    let decision: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(decision["hookSpecificOutput"]["permissionDecision"], "deny");
}

#[test]
fn an_allowed_command_prints_nothing() {
    // Silence lets the agent's own permission handling continue.
    let output = guard(&["claude"], &payload("sops-age-key check"));
    assert_eq!(stdout(&output), "");
}

#[test]
fn a_deny_exits_zero() {
    /* The decision travels in the JSON; under Claude Code, exit 2 is a
     * different, cruder block and any other code a broken hook. */
    let output = guard(&["claude"], &payload("sops-age-key identity"));
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn an_allow_exits_zero() {
    let output = guard(&["claude"], &payload("ls"));
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn input_that_is_not_json_prints_a_deny() {
    let output = guard(&["claude"], "not json at all");
    let decision: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(decision["hookSpecificOutput"]["permissionDecision"], "deny");
}

#[test]
fn nothing_is_written_to_stderr() {
    for command in ["sops-age-key identity", "hass-cli state get sun.sun"] {
        let output = guard(&["claude"], &payload(command));
        assert_eq!(String::from_utf8_lossy(&output.stderr), "", "{command}");
    }
}

#[test]
fn an_unknown_agent_exits_two() {
    /* Exit 2 blocks the tool call under Claude Code, so a misconfigured hook
     * refuses rather than waves everything through. */
    let output = guard(&["frobnicate"], &payload("ls"));
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn a_missing_agent_exits_two() {
    let output = guard(&[], &payload("ls"));
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn usage_names_the_agents() {
    let output = guard(&[], "");
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("claude"),
        "{output:?}"
    );
}

/* Silence and exit 0 is an allow, so a deny that cannot be written must not
 * look like one. The guard reads all of stdin before it writes, so closing
 * the stdout pipe first makes that write fail. */
#[test]
fn a_deny_that_cannot_be_written_exits_two() {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = Command::new(env!("CARGO_BIN_EXE_deny-unsafe-commands"))
        .arg("claude")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    child
        .stdin
        .take()
        .unwrap()
        .write_all(payload("sops-age-key identity").as_bytes())
        .unwrap();
    assert_eq!(child.wait().unwrap().code(), Some(2));
}
