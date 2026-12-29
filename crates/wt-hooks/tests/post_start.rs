//! The built `wt-hooks post-start`, against mise, gh, pnpm and npm stubs that
//! are the whole PATH, so leaving a stub out leaves its tool genuinely
//! absent. Which setup it picks is covered by the unit tests; these cover the
//! probes and the commands they lead to.

use gtbuchanan_test_utils::Sandbox;
use std::process::{Command, Output};

/// The one question the hook asks gh about pull request 7.
const LOOKUP: [&str; 7] = [
    "pr",
    "view",
    "7",
    "--json",
    "isCrossRepository",
    "--jq",
    ".isCrossRepository",
];

/// A worktree whose mise config is `readable` and defines `tasks`, plus
/// package-manager stubs. mise fails whatever else it is asked, as it does
/// for a task it doesn't know; gh fails until a test answers the lookup.
fn sandbox(readable: bool, tasks: &[&str]) -> Sandbox {
    let sandbox = Sandbox::new();
    std::fs::create_dir_all(sandbox.root().join("wt")).unwrap();
    let wt = wt(&sandbox);
    let _ = sandbox.failing_stub("bin/mise", 1);
    if readable {
        sandbox.answer_when("bin/mise", &in_worktree(&wt, &["tasks", "ls"]), "");
    }
    for task in tasks {
        let info = in_worktree(&wt, &["tasks", "info", task]);
        sandbox.answer_when("bin/mise", &info, "");
        sandbox.answer_when("bin/mise", &in_worktree(&wt, &["run", task]), "");
    }
    let _ = sandbox.failing_stub("bin/gh", 1);
    let _ = sandbox.answering_stub("bin/pnpm", "");
    let _ = sandbox.answering_stub("bin/npm", "");
    sandbox
}

/// A mise call's arguments, run against the worktree `wt`.
fn in_worktree<'a>(wt: &'a str, args: &[&'a str]) -> Vec<&'a str> {
    [&["-C", wt][..], args].concat()
}

/// gh answering whether pull request 7 comes from another repository.
fn cross_repository(sandbox: &Sandbox, answer: &str) {
    sandbox.answer_when("bin/gh", &LOOKUP, answer);
}

fn run(sandbox: &Sandbox, command: impl FnOnce(&mut Command) -> &mut Command) -> Output {
    let mut hook = Command::new(env!("CARGO_BIN_EXE_wt-hooks"));
    hook.arg("post-start");
    hook.arg(sandbox.root().join("wt"))
        .env("PATH", sandbox.root().join("bin"));
    sandbox.output(command(&mut hook))
}

fn for_pull_request(hook: &mut Command) -> &mut Command {
    hook.args(["--pr", "7"])
}

fn wt(sandbox: &Sandbox) -> String {
    sandbox.root().join("wt").display().to_string()
}

fn lockfile(sandbox: &Sandbox, name: &str) {
    std::fs::write(sandbox.root().join("wt").join(name), "").unwrap();
}

/// Takes the stub at `relative` off PATH.
fn remove(sandbox: &Sandbox, relative: &str) {
    let stub = format!("{relative}{}", std::env::consts::EXE_SUFFIX);
    std::fs::remove_file(sandbox.root().join(stub)).unwrap();
}

/// Whether mise's last call ran the prepare task, which is the last thing
/// the hook asks it.
fn prepared(sandbox: &Sandbox) -> bool {
    sandbox
        .recorded_args("bin/mise")
        .is_some_and(|args| args.ends_with(&["run".into(), "prepare".into()]))
}

#[test]
fn runs_the_prepare_task_in_the_worktree() {
    let sandbox = sandbox(true, &["prepare"]);
    let _ = run(&sandbox, |hook| hook);
    assert_eq!(
        sandbox.recorded_args("bin/mise"),
        Some(vec![
            "-C".into(),
            wt(&sandbox),
            "run".into(),
            "prepare".into()
        ])
    );
}

#[test]
fn installs_with_pnpm_in_the_worktree() {
    let sandbox = sandbox(true, &[]);
    lockfile(&sandbox, "pnpm-lock.yaml");
    let _ = run(&sandbox, |hook| hook);
    assert_eq!(
        sandbox.recorded_args("bin/pnpm"),
        Some(vec![
            "-C".into(),
            wt(&sandbox),
            "install".into(),
            "--frozen-lockfile".into()
        ])
    );
}

#[test]
fn installs_with_npm_in_the_worktree() {
    let sandbox = sandbox(true, &[]);
    lockfile(&sandbox, "package-lock.json");
    let _ = run(&sandbox, |hook| hook);
    assert_eq!(
        sandbox.recorded_args("bin/npm"),
        Some(vec!["--prefix".into(), wt(&sandbox), "ci".into()])
    );
}

#[test]
fn installs_with_pnpm_without_mise() {
    let sandbox = sandbox(true, &["prepare"]);
    remove(&sandbox, "bin/mise");
    lockfile(&sandbox, "pnpm-lock.yaml");
    let _ = run(&sandbox, |hook| hook);
    assert_eq!(sandbox.runs("bin/pnpm"), 1);
}

#[test]
fn runs_nothing_for_an_untrusted_config() {
    let sandbox = sandbox(false, &["prepare"]);
    lockfile(&sandbox, "pnpm-lock.yaml");
    let _ = run(&sandbox, |hook| hook);
    /* The one call is the trust probe. */
    assert_eq!((sandbox.runs("bin/mise"), sandbox.runs("bin/pnpm")), (1, 0));
}

#[test]
fn reports_an_untrusted_config() {
    let sandbox = sandbox(false, &["prepare"]);
    let output = run(&sandbox, |hook| hook);
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("not trusted"),
        "{output:?}"
    );
}

#[test]
fn succeeds_for_an_untrusted_config() {
    let sandbox = sandbox(false, &["prepare"]);
    let output = run(&sandbox, |hook| hook);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
}

#[test]
fn exits_with_the_status_of_a_failed_setup() {
    let sandbox = sandbox(true, &[]);
    let _ = sandbox.failing_stub("bin/pnpm", 3);
    lockfile(&sandbox, "pnpm-lock.yaml");
    let output = run(&sandbox, |hook| hook);
    assert_eq!(output.status.code(), Some(3), "{output:?}");
}

#[test]
fn exits_127_when_the_package_manager_is_missing() {
    let sandbox = sandbox(true, &[]);
    remove(&sandbox, "bin/pnpm");
    lockfile(&sandbox, "pnpm-lock.yaml");
    let output = run(&sandbox, |hook| hook);
    assert_eq!(output.status.code(), Some(127), "{output:?}");
}

#[test]
fn looks_the_pull_request_up_from_the_worktree() {
    let sandbox = sandbox(true, &["prepare"]);
    cross_repository(&sandbox, "false\n");
    let _ = run(&sandbox, for_pull_request);
    assert_eq!(
        sandbox.recorded_cwd("bin/gh"),
        Some(std::fs::canonicalize(sandbox.root().join("wt")).unwrap())
    );
}

#[test]
fn skips_setup_for_a_forks_pull_request() {
    let sandbox = sandbox(true, &["prepare"]);
    cross_repository(&sandbox, "true\n");
    let _ = run(&sandbox, for_pull_request);
    assert!(!prepared(&sandbox));
}

#[test]
fn reports_a_forks_pull_request() {
    let sandbox = sandbox(true, &["prepare"]);
    cross_repository(&sandbox, "true\n");
    let output = run(&sandbox, for_pull_request);
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("fork"),
        "{output:?}"
    );
}

#[test]
fn succeeds_for_a_forks_pull_request() {
    let sandbox = sandbox(true, &["prepare"]);
    cross_repository(&sandbox, "true\n");
    let output = run(&sandbox, for_pull_request);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
}

#[test]
fn runs_setup_for_a_same_repository_pull_request() {
    let sandbox = sandbox(true, &["prepare"]);
    cross_repository(&sandbox, "false\n");
    let _ = run(&sandbox, for_pull_request);
    assert!(prepared(&sandbox));
}

#[test]
fn skips_setup_when_the_pull_request_lookup_fails() {
    let sandbox = sandbox(true, &["prepare"]);
    let _ = run(&sandbox, for_pull_request);
    assert!(!prepared(&sandbox));
}

#[test]
fn skips_setup_for_a_pull_request_without_gh() {
    let sandbox = sandbox(true, &["prepare"]);
    remove(&sandbox, "bin/gh");
    let _ = run(&sandbox, for_pull_request);
    assert!(!prepared(&sandbox));
}

#[test]
fn rejects_a_call_without_a_worktree() {
    let sandbox = sandbox(true, &["prepare"]);
    let mut hook = Command::new(env!("CARGO_BIN_EXE_wt-hooks"));
    hook.arg("post-start");
    hook.env("PATH", sandbox.root().join("bin"));
    let output = sandbox.output(&mut hook);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
}

#[test]
fn rejects_an_unknown_hook() {
    let sandbox = sandbox(true, &["prepare"]);
    let mut hook = Command::new(env!("CARGO_BIN_EXE_wt-hooks"));
    hook.arg("post-merge").arg(sandbox.root().join("wt"));
    let output = sandbox.output(&mut hook);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
}
