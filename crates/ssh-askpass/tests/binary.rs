//! Runs the built binary against native stubs for the bw wrapper, bw and
//! ssh, and on Termux termux-dialog, so no dialog is raised, no vault is
//! reached and no ssh config is read. How each prompt is answered is tested
//! in the library; these cover what crosses the process boundary: the prompt
//! argument, the answer on stdout and the exit status. Windows' dialogs need
//! a desktop, so only the vault path, which raises none, runs there.

use gtbuchanan_test_utils::Sandbox;
use std::process::{Command, Output};

const ITEM: &str = r#"[{"login":{"uris":[{"uri":"ssh://sw01"}],"password":"hunter2"}}]"#;

/* termux-dialog records its arguments and answers `typed`; the wrapper
 * prints a session; bw prints `items` for every call, which the vault
 * discards for its sync; the prefix's ssh -G resolves to sw01. */
#[cfg(unix)]
fn sandbox(typed: &str, items: &str) -> Sandbox {
    let sandbox = Sandbox::new();
    let _ = sandbox.answering_stub(
        "bin/termux-dialog",
        &format!(r#"{{"code":-1,"text":"{typed}"}}"#),
    );
    let _ = sandbox.answering_stub("home/.local/bin/wrappers/bw", "s3ss");
    let _ = sandbox.answering_stub("bin/bw", items);
    let _ = sandbox.answering_stub("prefix/bin/ssh", "hostname sw01\n");
    sandbox
}

/* Windows reaches the vault through the wrapper alone, for the session and
 * the search both, so it prints `items` for each; ssh -G on PATH resolves to
 * sw01. */
#[cfg(windows)]
fn sandbox(items: &str) -> Sandbox {
    let sandbox = Sandbox::new();
    let _ = sandbox.answering_stub("home/.local/bin/wrappers/bw", items);
    let _ = sandbox.answering_stub("bin/ssh", "hostname sw01\n");
    sandbox
}

fn askpass(sandbox: &Sandbox) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ssh-askpass"));
    command.env("PATH", sandbox.path_with("bin"));
    #[cfg(unix)]
    command
        .env("HOME", sandbox.root().join("home"))
        .env("TERMUX__PREFIX", sandbox.root().join("prefix"));
    #[cfg(windows)]
    command.env("USERPROFILE", sandbox.root().join("home"));
    command
}

fn run(sandbox: &Sandbox, args: &[&str]) -> Output {
    sandbox.output(askpass(sandbox).args(args))
}

#[test]
fn answers_a_password_prompt_from_the_vault() {
    #[cfg(unix)]
    let sandbox = sandbox("typed", ITEM);
    #[cfg(windows)]
    let sandbox = sandbox(ITEM);

    let output = run(&sandbox, &["admin@sw01's password: "]);

    assert_eq!(output.stdout, b"hunter2", "{output:?}");
}

#[cfg(unix)]
#[test]
fn writes_the_answer_without_a_newline() {
    let sandbox = sandbox("phrase", "[]");
    let output = run(&sandbox, &["Enter passphrase for key: "]);
    assert_eq!(output.stdout, b"phrase", "{output:?}");
}

#[cfg(unix)]
#[test]
fn exits_zero_with_an_answer() {
    let sandbox = sandbox("phrase", "[]");
    let output = run(&sandbox, &["Enter passphrase for key: "]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
}

#[cfg(unix)]
#[test]
fn exits_one_when_the_dialog_is_cancelled() {
    let sandbox = sandbox("", "[]");
    let output = run(&sandbox, &["Enter passphrase for key: "]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
}

#[cfg(unix)]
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

#[cfg(unix)]
#[test]
fn asks_a_generic_question_without_a_prompt() {
    let sandbox = sandbox("phrase", "[]");
    let _ = run(&sandbox, &[]);
    let args = sandbox
        .recorded_args("bin/termux-dialog")
        .unwrap_or_default();
    assert!(
        args.ends_with(&["-i".into(), "Enter passphrase".into()]),
        "{args:?}"
    );
}
