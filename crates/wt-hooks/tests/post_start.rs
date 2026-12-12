//! The built `wt-hooks post-start`, against mise, pnpm and npm stubs that are the
//! whole PATH, so leaving the mise stub out leaves mise genuinely absent.
//! Which setup it picks is covered by the unit tests; these cover the probes
//! and the commands they lead to.
#![cfg(unix)]

use dotfiles_test_utils::Sandbox;
use std::process::{Command, Output};

/// A worktree whose mise config is `readable` and defines `tasks`, plus
/// package-manager stubs. Every stub logs its arguments to `calls`.
fn sandbox(readable: bool, tasks: &str) -> Sandbox {
    let sandbox = Sandbox::new();
    std::fs::create_dir_all(sandbox.root().join("wt")).unwrap();
    sandbox.stub(
        "bin/mise",
        &format!(
            r#"echo "mise $*" >>"$SANDBOX/calls"
[ "$3" = tasks ] || exit 0
{readable} || exit 1
case "$4" in
ls) exit 0 ;;
info) case " {tasks} " in *" $5 "*) exit 0 ;; *) exit 1 ;; esac ;;
esac
"#
        ),
    );
    for manager in ["pnpm", "npm"] {
        sandbox.stub(
            &format!("bin/{manager}"),
            &format!(r#"echo "{manager} $*" >>"$SANDBOX/calls"; exit "${{STUB_EXIT:-0}}""#),
        );
    }
    sandbox
}

fn run(sandbox: &Sandbox, command: impl FnOnce(&mut Command) -> &mut Command) -> Output {
    let mut hook = Command::new(env!("CARGO_BIN_EXE_wt-hooks"));
    hook.arg("post-start");
    hook.arg(sandbox.root().join("wt"))
        .env("PATH", sandbox.root().join("bin"));
    sandbox.output(command(&mut hook))
}

fn calls(sandbox: &Sandbox) -> String {
    sandbox.read("calls").unwrap_or_default()
}

fn wt(sandbox: &Sandbox) -> String {
    sandbox.root().join("wt").display().to_string()
}

fn lockfile(sandbox: &Sandbox, name: &str) {
    std::fs::write(sandbox.root().join("wt").join(name), "").unwrap();
}

#[test]
fn runs_the_prepare_task_in_the_worktree() {
    let sandbox = sandbox(true, "prepare");
    let _ = run(&sandbox, |hook| hook);
    assert!(
        calls(&sandbox).contains(&format!("mise -C {} run prepare\n", wt(&sandbox))),
        "{}",
        calls(&sandbox)
    );
}

#[test]
fn installs_with_pnpm_in_the_worktree() {
    let sandbox = sandbox(true, "");
    lockfile(&sandbox, "pnpm-lock.yaml");
    let _ = run(&sandbox, |hook| hook);
    assert!(
        calls(&sandbox).ends_with(&format!(
            "pnpm -C {} install --frozen-lockfile\n",
            wt(&sandbox)
        )),
        "{}",
        calls(&sandbox)
    );
}

#[test]
fn installs_with_npm_in_the_worktree() {
    let sandbox = sandbox(true, "");
    lockfile(&sandbox, "package-lock.json");
    let _ = run(&sandbox, |hook| hook);
    assert!(
        calls(&sandbox).ends_with(&format!("npm --prefix {} ci\n", wt(&sandbox))),
        "{}",
        calls(&sandbox)
    );
}

#[test]
fn installs_with_pnpm_without_mise() {
    let sandbox = sandbox(true, "prepare");
    std::fs::remove_file(sandbox.root().join("bin/mise")).unwrap();
    lockfile(&sandbox, "pnpm-lock.yaml");
    let _ = run(&sandbox, |hook| hook);
    assert_eq!(
        calls(&sandbox),
        format!("pnpm -C {} install --frozen-lockfile\n", wt(&sandbox))
    );
}

#[test]
fn runs_nothing_for_an_untrusted_config() {
    let sandbox = sandbox(false, "prepare");
    lockfile(&sandbox, "pnpm-lock.yaml");
    let _ = run(&sandbox, |hook| hook);
    assert_eq!(
        calls(&sandbox),
        format!("mise -C {} tasks ls\n", wt(&sandbox))
    );
}

#[test]
fn reports_an_untrusted_config() {
    let sandbox = sandbox(false, "prepare");
    let output = run(&sandbox, |hook| hook);
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("not trusted"),
        "{output:?}"
    );
}

#[test]
fn succeeds_for_an_untrusted_config() {
    let sandbox = sandbox(false, "prepare");
    let output = run(&sandbox, |hook| hook);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
}

#[test]
fn exits_with_the_status_of_a_failed_setup() {
    let sandbox = sandbox(true, "");
    lockfile(&sandbox, "pnpm-lock.yaml");
    let output = run(&sandbox, |hook| hook.env("STUB_EXIT", "3"));
    assert_eq!(output.status.code(), Some(3), "{output:?}");
}

#[test]
fn exits_127_when_the_package_manager_is_missing() {
    let sandbox = sandbox(true, "");
    std::fs::remove_file(sandbox.root().join("bin/pnpm")).unwrap();
    lockfile(&sandbox, "pnpm-lock.yaml");
    let output = run(&sandbox, |hook| hook);
    assert_eq!(output.status.code(), Some(127), "{output:?}");
}

#[test]
fn rejects_a_call_without_a_worktree() {
    let sandbox = sandbox(true, "prepare");
    let mut hook = Command::new(env!("CARGO_BIN_EXE_wt-hooks"));
    hook.arg("post-start");
    hook.env("PATH", sandbox.root().join("bin"));
    let output = sandbox.output(&mut hook);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
}

#[test]
fn rejects_an_unknown_hook() {
    let sandbox = sandbox(true, "prepare");
    let mut hook = Command::new(env!("CARGO_BIN_EXE_wt-hooks"));
    hook.arg("post-merge").arg(sandbox.root().join("wt"));
    let output = sandbox.output(&mut hook);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
}
