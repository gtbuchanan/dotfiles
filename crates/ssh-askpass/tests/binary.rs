//! Runs the built binary against stubs for termux-dialog, the bw wrapper, bw
//! and the prefix's ssh, so no dialog is raised, no vault is reached and no
//! ssh config is read. How each prompt is
//! answered is tested in the library; these cover what crosses the process
//! boundary: the prompt argument, the answer on stdout and the exit status.
#![cfg(unix)]

use dotfiles_test_utils::Sandbox;
use std::process::{Command, Output};

/* termux-dialog records its arguments, one per line, and answers `typed`;
 * the wrapper prints a session; bw prints `items` for a listing; ssh -G
 * resolves a host to itself. */
fn sandbox(typed: &str, items: &str) -> Sandbox {
    let sandbox = Sandbox::new();
    sandbox.stub(
        "bin/termux-dialog",
        &format!(
            "for arg in \"$@\"; do printf '%s\\n' \"$arg\"; done >\"$SANDBOX/dialog.args\"\nprintf '%s' '{{\"code\":-1,\"text\":\"{typed}\"}}'\n"
        ),
    );
    sandbox.stub("home/.local/bin/wrappers/bw", "printf s3ss\n");
    sandbox.stub(
        "bin/bw",
        &format!("[ \"$1\" = list ] || exit 0\nprintf '%s' '{items}'\n"),
    );
    sandbox.stub("prefix/bin/ssh", "printf 'hostname %s\\n' \"$2\"\n");
    sandbox
}

fn askpass(sandbox: &Sandbox) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ssh-askpass"));
    command
        .env("HOME", sandbox.root().join("home"))
        .env("PATH", sandbox.path_with("bin"))
        .env("TERMUX__PREFIX", sandbox.root().join("prefix"));
    command
}

fn run(sandbox: &Sandbox, args: &[&str]) -> Output {
    sandbox.output(askpass(sandbox).args(args))
}

#[test]
fn writes_the_answer_without_a_newline() {
    let sandbox = sandbox("phrase", "[]");
    let output = run(&sandbox, &["Enter passphrase for key: "]);
    assert_eq!(output.stdout, b"phrase", "{output:?}");
}

#[test]
fn exits_zero_with_an_answer() {
    let sandbox = sandbox("phrase", "[]");
    let output = run(&sandbox, &["Enter passphrase for key: "]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
}

#[test]
fn exits_one_when_the_dialog_is_cancelled() {
    let sandbox = sandbox("", "[]");
    let output = run(&sandbox, &["Enter passphrase for key: "]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
}

#[test]
fn answers_a_prompt_that_is_not_utf8() {
    // A key path is bytes, and ssh puts it in the prompt as it found it.
    use std::os::unix::ffi::OsStrExt;
    let sandbox = sandbox("phrase", "[]");
    let output = sandbox.output(askpass(&sandbox).arg(std::ffi::OsStr::from_bytes(
        b"Enter passphrase for key 'id_caf\xe9': ",
    )));
    assert_eq!(output.stdout, b"phrase", "{output:?}");
}

#[test]
fn asks_a_generic_question_without_a_prompt() {
    let sandbox = sandbox("phrase", "[]");
    let _ = run(&sandbox, &[]);
    assert!(
        sandbox
            .read("dialog.args")
            .unwrap_or_default()
            .ends_with("-i\nEnter passphrase\n"),
        "{:?}",
        sandbox.read("dialog.args")
    );
}

#[test]
fn answers_a_password_prompt_from_the_vault() {
    let sandbox = sandbox(
        "typed",
        r#"[{"login":{"uris":[{"uri":"ssh://sw01"}],"password":"hunter2"}}]"#,
    );
    let output = run(&sandbox, &["admin@sw01's password: "]);
    assert_eq!(output.stdout, b"hunter2", "{output:?}");
}
