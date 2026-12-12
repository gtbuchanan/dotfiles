//! The built `wt-hooks pre-start`, against git and mise stubs that are the
//! whole PATH. What it mirrors is covered by the unit tests; these cover the
//! commands it runs and where it copies.
#![cfg(unix)]

use dotfiles_test_utils::Sandbox;
use std::process::{Command, Output};

const LISTING: &str = "src/appsettings.local.json\nnode_modules/\n";

/// A primary worktree `main` and a fresh one `wt` cloned from a repository
/// of ours. git lists `LISTING` from the primary, and mise logs its calls to
/// `calls`.
fn sandbox() -> Sandbox {
    let sandbox = Sandbox::new();
    std::fs::create_dir_all(sandbox.root().join("main")).unwrap();
    std::fs::create_dir_all(sandbox.root().join("wt")).unwrap();
    sandbox.stub(
        "bin/git",
        &format!(
            "case \"$*\" in
*ls-files*) printf '{}' ;;
*\"remote get-url origin\") echo https://github.com/gtbuchanan/example.git ;;
esac
",
            LISTING.replace('\n', "\\n")
        ),
    );
    sandbox.stub("bin/mise", r#"echo "mise $*" >>"$SANDBOX/calls""#);
    sandbox
}

fn write(sandbox: &Sandbox, relative: &str, contents: &str) {
    let path = sandbox.root().join(relative);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, contents).unwrap();
}

fn hook(sandbox: &Sandbox) -> Command {
    let mut hook = Command::new(env!("CARGO_BIN_EXE_wt-hooks"));
    hook.arg("pre-start")
        .arg(sandbox.root().join("wt"))
        .env("PATH", sandbox.root().join("bin"));
    hook
}

fn run(sandbox: &Sandbox) -> Output {
    sandbox.output(hook(sandbox).arg(sandbox.root().join("main")))
}

#[test]
fn mirrors_a_listed_file_into_its_directory() {
    let sandbox = sandbox();
    write(&sandbox, "main/src/appsettings.local.json", "{}");
    let _ = run(&sandbox);
    assert_eq!(
        sandbox.read("wt/src/appsettings.local.json").as_deref(),
        Some("{}")
    );
}

#[test]
fn copies_visual_studio_state() {
    let sandbox = sandbox();
    write(&sandbox, "main/.vs/App/v17/.suo", "layout");
    let _ = run(&sandbox);
    assert_eq!(
        sandbox.read("wt/.vs/App/v17/.suo").as_deref(),
        Some("layout")
    );
}

#[test]
fn leaves_trust_to_mise() {
    let sandbox = sandbox();
    write(&sandbox, "wt/mise.toml", "");
    let _ = run(&sandbox);
    assert_eq!(sandbox.read("calls"), None);
}

#[test]
fn succeeds_when_a_listed_file_is_gone() {
    let sandbox = sandbox();
    let output = run(&sandbox);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
}

#[test]
fn rejects_a_call_without_the_primary_worktree() {
    let sandbox = sandbox();
    let output = sandbox.output(&mut hook(&sandbox));
    assert_eq!(output.status.code(), Some(2), "{output:?}");
}

#[test]
fn rejects_a_pull_request_argument() {
    let sandbox = sandbox();
    let output = sandbox.output(hook(&sandbox).arg(sandbox.root().join("main")).arg("42"));
    assert_eq!(output.status.code(), Some(2), "{output:?}");
}
