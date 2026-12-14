//! Runs the built launcher against a sandboxed home whose PowerShell install
//! is a stub recording its arguments and environment. Stdin is a pipe, so
//! the launcher runs it directly.
#![cfg(unix)]

use dotfiles_test_utils::Sandbox;
use std::process::{Command, Output};

fn fixture() -> Sandbox {
    let sandbox = Sandbox::new();
    let _ = sandbox.recording_stub(
        "home/.local/share/powershell/current/pwsh",
        r#"printf '%s\n' "${LD_PRELOAD-<unset>}" >"$SANDBOX/pwsh.preload"
exit "${STUB_PWSH_EXIT:-0}"
"#,
    );
    sandbox
}

fn pwsh(sandbox: &Sandbox, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_pwsh"));
    command
        .args(args)
        .env("LD_PRELOAD", "libtermux-exec.so")
        .env("HOME", sandbox.root().join("home"))
        .env("TERMUX__PREFIX", sandbox.root().join("prefix"));
    command
}

fn run(sandbox: &Sandbox, command: &mut Command) -> Output {
    sandbox.output_with_stdin(command, b"")
}

#[test]
fn runs_the_current_install_with_the_arguments() {
    let sandbox = fixture();

    let _ = run(&sandbox, &mut pwsh(&sandbox, &["-c", "Get-Date"]));

    assert_eq!(
        sandbox.recorded_args("home/.local/share/powershell/current/pwsh"),
        Some(vec!["-c".into(), "Get-Date".into()])
    );
}

#[test]
fn runs_it_without_termux_exec() {
    let sandbox = fixture();

    let _ = run(&sandbox, &mut pwsh(&sandbox, &[]));

    assert_eq!(sandbox.read("pwsh.preload").as_deref(), Some("<unset>\n"));
}

#[test]
fn exits_with_its_status() {
    let sandbox = fixture();

    let output = run(&sandbox, pwsh(&sandbox, &[]).env("STUB_PWSH_EXIT", "5"));

    assert_eq!(output.status.code(), Some(5));
}
