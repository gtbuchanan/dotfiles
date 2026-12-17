//! Runs the built wrapper on the paths that never reach the keystore: a
//! subcommand that needs no session, a session the caller already holds, and
//! a bad `bw session`. Everything that unlocks is tested in the library,
//! against a fake store. The real bw is a native stub under `PNPM_HOME` that
//! records its arguments and the `BW_SESSION` it saw.
//!
//! On Termux the binary drives the real keystore and dialogs, so PATH leads
//! with Termux:API stubs that fail and count their runs, and every run fails
//! if one was reached: a regression that unlocks must not create keys or
//! raise dialogs on the device running the tests.
#![cfg(unix)]

use dotfiles_test_utils::Sandbox;
use std::process::{Command, Output};

const BW: &str = "pnpm/bin/bw";
const TERMUX_API: [&str; 3] = ["termux-dialog", "termux-fingerprint", "termux-keystore"];

/// A sandbox whose real bw answers nothing and exits `code`.
fn fixture(code: u8) -> Sandbox {
    let sandbox = Sandbox::new();
    let _ = sandbox.failing_stub(BW, code);
    sandbox.record_env(BW, "BW_SESSION");
    for program in TERMUX_API {
        let _ = sandbox.failing_stub(&format!("termux-api/{program}"), 1);
    }
    sandbox
}

/* BW_SESSION is cleared so a test sets it only when it is the subject. */
fn bw(sandbox: &Sandbox, args: &[&str]) -> Command {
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
    for program in TERMUX_API {
        assert_eq!(
            sandbox.runs(&format!("termux-api/{program}")),
            0,
            "reached {program}"
        );
    }
    output
}

#[test]
fn passes_arguments_to_bw_verbatim() {
    let sandbox = fixture(0);

    run(
        &sandbox,
        &mut bw(
            &sandbox,
            &["get", "item", "two words", "--session", "CALLER"],
        ),
    );

    assert_eq!(
        sandbox.recorded_args(BW),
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
    let sandbox = fixture(0);

    run(&sandbox, &mut bw(&sandbox, &["status"]));

    assert_eq!(
        (sandbox.runs(BW), sandbox.recorded_env(BW, "BW_SESSION")),
        (1, None)
    );
}

#[test]
fn keeps_a_session_the_caller_supplied() {
    let sandbox = fixture(0);

    run(
        &sandbox,
        bw(&sandbox, &["get", "item", "x"]).env("BW_SESSION", "CALLER"),
    );

    assert_eq!(
        sandbox.recorded_env(BW, "BW_SESSION").as_deref(),
        Some("CALLER")
    );
}

#[test]
fn exits_with_the_status_of_bw() {
    let sandbox = fixture(3);

    let output = run(&sandbox, &mut bw(&sandbox, &["status"]));

    assert_eq!(output.status.code(), Some(3));
}

#[test]
fn finds_bw_under_home_without_pnpm_home() {
    let sandbox = fixture(0);
    let _ = sandbox.failing_stub("home/.local/share/pnpm/bin/bw", 0);

    run(&sandbox, bw(&sandbox, &["status"]).env_remove("PNPM_HOME"));

    assert_eq!(
        sandbox.recorded_args("home/.local/share/pnpm/bin/bw"),
        Some(vec!["status".into()])
    );
}

#[test]
fn refuses_a_session_command_without_a_subcommand() {
    let sandbox = fixture(0);

    let output = run(&sandbox, &mut bw(&sandbox, &["session"]));

    assert_eq!((output.status.code(), output.stdout.len()), (Some(2), 0));
}

#[test]
fn does_not_run_bw_for_a_bad_session_command() {
    let sandbox = fixture(0);

    run(&sandbox, &mut bw(&sandbox, &["session", "frobnicate"]));

    assert_eq!(sandbox.runs(BW), 0);
}
