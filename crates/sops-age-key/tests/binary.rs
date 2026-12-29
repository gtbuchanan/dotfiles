//! Runs the built binary against stubs for bw and the bw wrapper's
//! `session key`, so no vault is reached and no fingerprint is asked for.
//! Selecting the identity is tested in the library; these cover what crosses
//! the process boundary: the arguments, the streams and the exit status.
#![cfg(unix)]

use gtbuchanan_test_utils::Sandbox;
use std::process::{Command, Output};

const IDENTITY: &str =
    "AGE-SECRET-KEY-1QQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQSTUB1";

/* A secure note as `bw list items` prints one, holding keys.txt verbatim. */
fn items() -> String {
    format!(
        r##"[{{"type":2,"name":"SOPS/AGE Key","notes":"# public key: age1stub\n{IDENTITY}\n"}}]"##
    )
}

/* The wrapper prints a session unless `LOCKED` is set; bw records its
 * arguments and prints `items` for a listing. */
fn sandbox(items: &str) -> Sandbox {
    let sandbox = Sandbox::new();
    sandbox.stub(
        "home/.local/bin/wrappers/bw",
        "[ -z \"${LOCKED-}\" ] || exit 1\nprintf s3ss\n",
    );
    sandbox.stub(
        "bin/bw",
        &format!(
            "printf '%s\\n' \"$*\" >>\"$SANDBOX/bw.calls\"\n[ \"$1\" = list ] || exit 0\nprintf '%s' '{items}'\n"
        ),
    );
    sandbox
}

fn run(sandbox: &Sandbox, args: &[&str], envs: &[(&str, &str)]) -> Output {
    sandbox.output(
        Command::new(env!("CARGO_BIN_EXE_sops-age-key"))
            .args(args)
            .env("HOME", sandbox.root().join("home"))
            .env("PATH", sandbox.path_with("bin"))
            .env_remove("SOPS_AGE_KEY_ITEM")
            .envs(envs.iter().copied()),
    )
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn prints_the_identity_with_no_arguments() {
    // sops runs SOPS_AGE_KEY_CMD with no arguments.
    let sandbox = sandbox(&items());
    let output = run(&sandbox, &[], &[]);
    assert_eq!(stdout(&output), format!("{IDENTITY}\n"), "{output:?}");
}

#[test]
fn searches_the_default_item_name() {
    let sandbox = sandbox(&items());
    let _ = run(&sandbox, &[], &[]);
    let calls = sandbox.read("bw.calls").unwrap_or_default();
    assert!(
        calls.contains("list items --search SOPS/AGE Key"),
        "{calls}"
    );
}

#[test]
fn searches_the_item_name_the_override_gives() {
    let sandbox = sandbox(&items());
    let _ = run(&sandbox, &[], &[("SOPS_AGE_KEY_ITEM", "Other Key")]);
    let calls = sandbox.read("bw.calls").unwrap_or_default();
    assert!(calls.contains("list items --search Other Key"), "{calls}");
}

#[test]
fn fails_when_the_vault_will_not_unlock() {
    let sandbox = sandbox(&items());
    let output = run(&sandbox, &[], &[("LOCKED", "1")]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
}

#[test]
fn writes_nothing_to_stdout_on_a_failure() {
    // sops would parse anything on stdout as an identity.
    let sandbox = sandbox(&items());
    let output = run(&sandbox, &[], &[("LOCKED", "1")]);
    assert_eq!(stdout(&output), "");
}

#[test]
fn writes_the_reason_to_stderr_under_its_name() {
    let sandbox = sandbox("[]");
    let output = run(&sandbox, &[], &[]);
    assert!(
        stderr(&output).starts_with("sops-age-key: no vault item matching"),
        "{output:?}"
    );
}

#[test]
fn check_reports_how_many_identities_resolved() {
    let sandbox = sandbox(&items());
    let output = run(&sandbox, &["check"], &[]);
    assert_eq!(stdout(&output), "1 age identity resolved\n", "{output:?}");
}

#[test]
fn check_never_emits_the_identity() {
    let sandbox = sandbox(&items());
    let output = run(&sandbox, &["check"], &[]);
    assert!(
        !stdout(&output).contains(IDENTITY) && !stderr(&output).contains(IDENTITY),
        "{output:?}"
    );
}

#[test]
fn check_reports_a_failure_on_stdout() {
    let sandbox = sandbox("[]");
    let output = run(&sandbox, &["check"], &[]);
    assert_eq!(stdout(&output), "no age identity resolved\n", "{output:?}");
}

#[test]
fn check_fails_when_nothing_resolves() {
    let sandbox = sandbox("[]");
    let output = run(&sandbox, &["check"], &[]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
}

#[test]
fn rejects_an_unknown_command() {
    let sandbox = sandbox(&items());
    let output = run(&sandbox, &["print"], &[]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
}
