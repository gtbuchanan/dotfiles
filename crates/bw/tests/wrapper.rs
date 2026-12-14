//! Runs the built wrapper on the paths that never reach the keystore: a
//! subcommand that needs no session, a session the caller already holds, and
//! a bad `bw session`. Everything that unlocks is tested in the library,
//! against a fake store. The real bw is a stub under `PNPM_HOME` that records
//! its arguments, one per line, and the `BW_SESSION` it saw.
//!
//! On Termux the binary drives the real keystore and dialogs, so PATH leads
//! with Termux:API stubs that refuse and record the call, and every run fails
//! if one was reached: a regression that unlocks must not create keys or
//! raise dialogs on the device running the tests.
#![cfg(unix)]

use dotfiles_test_utils::Sandbox;
use std::process::{Command, Output};

fn bw_stub(sandbox: &Sandbox, relative: &str) {
    let _ = sandbox.recording_stub(
        relative,
        r#"printf '%s\n' "${BW_SESSION-<unset>}" >"$SANDBOX/bw.session"
exit "${STUB_BW_EXIT:-0}"
"#,
    );
}

fn fixture() -> Sandbox {
    let sandbox = Sandbox::new();
    bw_stub(&sandbox, "pnpm/bin/bw");
    sandbox
}

/* BW_SESSION is cleared so a test sets it only when it is the subject. */
fn bw(sandbox: &Sandbox, args: &[&str]) -> Command {
    for program in ["termux-dialog", "termux-fingerprint", "termux-keystore"] {
        sandbox.stub(
            &format!("termux-api/{program}"),
            &format!("printf '%s\\n' {program} >>\"$SANDBOX/termux-api.calls\"\nexit 1\n"),
        );
    }
    let mut command = Command::new(env!("CARGO_BIN_EXE_bw"));
    command
        .args(args)
        .env_remove("BW_SESSION")
        .env("HOME", sandbox.root().join("home"))
        .env("PATH", sandbox.path_with("termux-api"))
        .env("PNPM_HOME", sandbox.root().join("pnpm"))
        .env("XDG_STATE_HOME", sandbox.root().join("state"));
    command
}

fn run(sandbox: &Sandbox, command: &mut Command) -> Output {
    let output = sandbox.output(command);
    assert_eq!(sandbox.read("termux-api.calls"), None, "reached Termux:API");
    output
}

#[test]
fn passes_arguments_to_bw_verbatim() {
    let sandbox = fixture();

    run(
        &sandbox,
        &mut bw(
            &sandbox,
            &["get", "item", "two words", "--session", "CALLER"],
        ),
    );

    assert_eq!(
        sandbox.recorded_args("pnpm/bin/bw"),
        Some(vec![
            "get".into(),
            "item".into(),
            "two words".into(),
            "--session".into(),
            "CALLER".into()
        ])
    );
}

#[test]
fn hands_bw_no_session_for_status() {
    let sandbox = fixture();

    run(&sandbox, &mut bw(&sandbox, &["status"]));

    assert_eq!(sandbox.read("bw.session").as_deref(), Some("<unset>\n"));
}

#[test]
fn keeps_a_session_the_caller_supplied() {
    let sandbox = fixture();

    run(
        &sandbox,
        bw(&sandbox, &["get", "item", "x"]).env("BW_SESSION", "CALLER"),
    );

    assert_eq!(sandbox.read("bw.session").as_deref(), Some("CALLER\n"));
}

#[test]
fn exits_with_the_status_of_bw() {
    let sandbox = fixture();

    let output = run(&sandbox, bw(&sandbox, &["status"]).env("STUB_BW_EXIT", "3"));

    assert_eq!(output.status.code(), Some(3));
}

#[test]
fn finds_bw_under_home_without_pnpm_home() {
    let sandbox = Sandbox::new();
    bw_stub(&sandbox, "home/.local/share/pnpm/bin/bw");

    run(&sandbox, bw(&sandbox, &["status"]).env_remove("PNPM_HOME"));

    assert_eq!(
        sandbox.recorded_args("home/.local/share/pnpm/bin/bw"),
        Some(vec!["status".into()])
    );
}

#[test]
fn refuses_a_session_command_without_a_subcommand() {
    let sandbox = fixture();

    let output = run(&sandbox, &mut bw(&sandbox, &["session"]));

    assert_eq!((output.status.code(), output.stdout.len()), (Some(2), 0));
}

#[test]
fn does_not_run_bw_for_a_bad_session_command() {
    let sandbox = fixture();

    run(&sandbox, &mut bw(&sandbox, &["session", "frobnicate"]));

    assert_eq!(sandbox.recorded_args("pnpm/bin/bw"), None);
}
