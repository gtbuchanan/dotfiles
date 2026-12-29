//! The built `psmux-layout restore`, against a psmux stub on PATH that logs
//! every call. What it creates is covered by the unit tests; these cover how
//! it reaches the server and reads the layout.
#![cfg(unix)]

use gtbuchanan_test_utils::Sandbox;
use std::process::Command;

/// A psmux stub that logs each call's arguments, one call per line, and
/// answers a creation with an index, after running `hook`.
fn stub(sandbox: &Sandbox, hook: &str) {
    sandbox.stub(
        "bin/psmux",
        &format!(
            r#"printf '%s\n' "$*" >>"$SANDBOX/calls"
{hook}
case "$*" in
*new-session*|*new-window*) echo 1.0 ;;
*list-panes\ -s*) exit 1 ;;
esac
"#
        ),
    );
}

fn write_layout(sandbox: &Sandbox, namespace: &str, sessions: &[&str]) {
    let sessions: Vec<String> = sessions
        .iter()
        .map(|name| {
            format!(
                r#"{{"name":"{name}","windows":[{{"name":"w","layout":"L","active":true,
                    "panes":[{{"cwd":"/repo","sessionId":null}}]}}]}}"#
            )
        })
        .collect();
    std::fs::write(
        sandbox.root().join("layout.json"),
        format!(
            r#"{{"namespace":"{namespace}","sessions":[{}]}}"#,
            sessions.join(",")
        ),
    )
    .unwrap();
}

fn restore(sandbox: &Sandbox) -> Vec<String> {
    let _ = sandbox.output(
        Command::new(env!("CARGO_BIN_EXE_psmux-layout"))
            .args(["restore", "--idle-timeout", "0", "--layout"])
            .arg(sandbox.root().join("layout.json"))
            .env("PATH", sandbox.root().join("bin")),
    );
    sandbox
        .read("calls")
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

#[test]
fn reaches_the_unnamed_default_server_with_a_bare_call() {
    let sandbox = Sandbox::new();
    stub(&sandbox, "");
    write_layout(&sandbox, "default", &["main"]);
    let calls = restore(&sandbox);
    assert_eq!(
        calls.first().map(String::as_str),
        Some("list-panes -s -t main -F #{pane_id}")
    );
    assert_eq!(calls.iter().filter(|call| call.contains("-L")).count(), 0);
}

#[test]
fn reaches_a_named_server_with_dash_l() {
    let sandbox = Sandbox::new();
    stub(&sandbox, "");
    write_layout(&sandbox, "custom", &["main"]);
    let calls = restore(&sandbox);
    assert_eq!(
        calls.first().map(String::as_str),
        Some("-L custom list-panes -s -t main -F #{pane_id}")
    );
    assert!(calls.iter().all(|call| call.starts_with("-L custom ")));
}

#[test]
fn does_nothing_without_a_layout() {
    let sandbox = Sandbox::new();
    stub(&sandbox, "");
    assert_eq!(restore(&sandbox), Vec::<String>::new());
}

/// Agent sessions started on the new server snapshot it into the same file
/// while the restore works through it. A restore that read the file again
/// would rebuild part of the old server and part of the new. The stub stands
/// in for that snapshot by rewriting the file once the first session exists.
#[test]
fn restores_the_layout_as_it_stood_when_the_restore_began() {
    let sandbox = Sandbox::new();
    stub(
        &sandbox,
        r#"case "$*" in *"new-session -d -s first"*)
  printf '{"sessions":[]}' >"$SANDBOX/layout.json" ;;
esac"#,
    );
    write_layout(&sandbox, "default", &["first", "second"]);
    let calls = restore(&sandbox);
    assert_eq!(
        calls
            .iter()
            .filter(|call| call.starts_with("new-session -d -s second "))
            .count(),
        1
    );
}
