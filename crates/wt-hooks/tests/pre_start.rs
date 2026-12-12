//! The built `wt-hooks pre-start`, against git, gh and mise stubs that are the
//! whole PATH. What it mirrors and trusts is covered by the unit tests; these
//! cover the commands it runs and where it copies.
#![cfg(unix)]

use dotfiles_test_utils::Sandbox;
use std::process::{Command, Output};

const LISTING: &str = "src/appsettings.local.json\nnode_modules/\n";

/// A primary worktree `main` and a fresh one `wt`. git lists `LISTING` from
/// the primary and answers `$STUB_ORIGIN` for the worktree's origin; gh
/// answers `$STUB_IS_FORK`. gh and mise log their calls to `calls`.
fn sandbox() -> Sandbox {
    let sandbox = Sandbox::new();
    std::fs::create_dir_all(sandbox.root().join("main")).unwrap();
    std::fs::create_dir_all(sandbox.root().join("wt")).unwrap();
    sandbox.stub(
        "bin/git",
        &format!(
            r#"case "$*" in
*ls-files*) printf '{}' ;;
*"remote get-url origin") echo "${{STUB_ORIGIN-https://github.com/gtbuchanan/example.git}}" ;;
esac
"#,
            LISTING.replace('\n', "\\n")
        ),
    );
    sandbox.stub(
        "bin/gh",
        r#"echo "$PWD gh $*" >>"$SANDBOX/calls"; echo "${STUB_IS_FORK-false}""#,
    );
    sandbox.stub("bin/mise", r#"echo "mise $*" >>"$SANDBOX/calls""#);
    sandbox
}

fn write(sandbox: &Sandbox, relative: &str, contents: &str) {
    let path = sandbox.root().join(relative);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, contents).unwrap();
}

fn run(sandbox: &Sandbox, pr: &str, env: &[(&str, &str)]) -> Output {
    let mut hook = Command::new(env!("CARGO_BIN_EXE_wt-hooks"));
    hook.arg("pre-start");
    hook.arg(sandbox.root().join("wt"))
        .arg(sandbox.root().join("main"))
        .arg(pr)
        .env("PATH", sandbox.root().join("bin"))
        .envs(env.iter().copied());
    sandbox.output(&mut hook)
}

fn calls(sandbox: &Sandbox) -> String {
    sandbox.read("calls").unwrap_or_default()
}

fn wt(sandbox: &Sandbox) -> String {
    sandbox.root().join("wt").display().to_string()
}

#[test]
fn mirrors_a_listed_file_into_its_directory() {
    let sandbox = sandbox();
    write(&sandbox, "main/src/appsettings.local.json", "{}");
    let _ = run(&sandbox, "", &[]);
    assert_eq!(
        sandbox.read("wt/src/appsettings.local.json").as_deref(),
        Some("{}")
    );
}

#[test]
fn copies_visual_studio_state() {
    let sandbox = sandbox();
    write(&sandbox, "main/.vs/App/v17/.suo", "layout");
    let _ = run(&sandbox, "", &[]);
    assert_eq!(
        sandbox.read("wt/.vs/App/v17/.suo").as_deref(),
        Some("layout")
    );
}

#[test]
fn trusts_the_worktree_config() {
    let sandbox = sandbox();
    write(&sandbox, "wt/mise.toml", "");
    let _ = run(&sandbox, "", &[]);
    assert_eq!(calls(&sandbox), format!("mise -C {} trust\n", wt(&sandbox)));
}

#[test]
fn looks_up_the_pull_request_from_the_worktree() {
    let sandbox = sandbox();
    write(&sandbox, "wt/mise.toml", "");
    let _ = run(&sandbox, "42", &[]);
    assert!(
        calls(&sandbox).starts_with(&format!(
            "{} gh pr view 42 --json isCrossRepository --jq .isCrossRepository\n",
            wt(&sandbox)
        )),
        "{}",
        calls(&sandbox)
    );
}

#[test]
fn trusts_a_same_repository_pull_request() {
    let sandbox = sandbox();
    write(&sandbox, "wt/mise.toml", "");
    let _ = run(&sandbox, "42", &[]);
    assert!(calls(&sandbox).ends_with(" trust\n"), "{}", calls(&sandbox));
}

#[test]
fn withholds_trust_from_a_fork_pull_request() {
    let sandbox = sandbox();
    write(&sandbox, "wt/mise.toml", "");
    let _ = run(&sandbox, "42", &[("STUB_IS_FORK", "true")]);
    assert!(!calls(&sandbox).contains("trust"), "{}", calls(&sandbox));
}

#[test]
fn withholds_trust_when_gh_is_missing() {
    let sandbox = sandbox();
    std::fs::remove_file(sandbox.root().join("bin/gh")).unwrap();
    write(&sandbox, "wt/mise.toml", "");
    let _ = run(&sandbox, "42", &[]);
    assert_eq!(calls(&sandbox), "");
}

#[test]
fn withholds_trust_from_a_third_party_origin() {
    let sandbox = sandbox();
    write(&sandbox, "wt/mise.toml", "");
    let _ = run(
        &sandbox,
        "",
        &[("STUB_ORIGIN", "https://github.com/someone-else/x.git")],
    );
    assert_eq!(calls(&sandbox), "");
}

#[test]
fn succeeds_when_a_listed_file_is_gone() {
    let sandbox = sandbox();
    let output = run(&sandbox, "", &[]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
}

#[test]
fn accepts_a_call_without_a_pull_request() {
    let sandbox = sandbox();
    let mut hook = Command::new(env!("CARGO_BIN_EXE_wt-hooks"));
    hook.arg("pre-start");
    hook.arg(sandbox.root().join("wt"))
        .arg(sandbox.root().join("main"))
        .env("PATH", sandbox.root().join("bin"));
    let output = sandbox.output(&mut hook);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
}

#[test]
fn rejects_a_call_without_the_primary_worktree() {
    let sandbox = sandbox();
    let mut hook = Command::new(env!("CARGO_BIN_EXE_wt-hooks"));
    hook.arg("pre-start");
    hook.arg(sandbox.root().join("wt"))
        .env("PATH", sandbox.root().join("bin"));
    let output = sandbox.output(&mut hook);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
}
