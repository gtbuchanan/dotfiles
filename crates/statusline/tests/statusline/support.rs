//! What every statusline test builds on: a payload, the built binary run
//! in a sandbox, and repositories to run it in.

use gtbuchanan_test_utils::Sandbox;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const SEP: &str = "\u{e0b0}";
pub const CAP: &str = "\u{e0b4}";
pub const ICON_BRANCH: &str = "\u{f418}";
pub const ICON_STAGED: &str = "\u{f046}";
pub const ICON_MODIFIED: &str = "\u{f044}";
pub const ICON_REBASE: &str = "\u{e728}";
pub const ICON_MERGE: &str = "\u{e727}";
pub const ICON_STASH: &str = "\u{f0c7}";

pub fn payload(cost: Option<f64>, dir: &str) -> String {
    let cost = cost.map_or_else(String::new, |cost| {
        format!(r#","cost":{{"total_cost_usd":{cost}}}"#)
    });
    let dir = serde_json::to_string(dir).unwrap();
    format!(
        r#"{{"model":{{"display_name":"Opus 5"}},"cwd":{dir},"workspace":{{"project_dir":{dir}}},"context_window":{{"used_percentage":8}}{cost}}}"#,
    )
}

/// The statusline run in `cwd` with `input` on stdin, as `(stdout, stderr)`.
pub fn run(sandbox: &Sandbox, cwd: &Path, input: &str, args: &[&str]) -> (String, String) {
    run_command(sandbox, &mut statusline(sandbox, cwd, args), input)
}

/// The statusline in `cwd`, with its cache and git config in the sandbox.
pub fn statusline(sandbox: &Sandbox, cwd: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_statusline"));
    command
        .arg("claude")
        .args(args)
        .current_dir(cwd)
        .env("TMPDIR", sandbox.root())
        .env("TEMP", sandbox.root())
        .env("TMP", sandbox.root())
        .env("GIT_CONFIG_GLOBAL", sandbox.root().join("gitconfig"))
        .env("GIT_CONFIG_NOSYSTEM", "1");
    command
}

/// `command` run with `input` on stdin, as `(stdout, stderr)`.
pub fn run_command(sandbox: &Sandbox, command: &mut Command, input: &str) -> (String, String) {
    let output = sandbox.output_with_stdin(command, input.as_bytes());
    (
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

/// The text a reader of the bar sees, with the colour escapes dropped.
pub fn visible(line: &str) -> String {
    let mut out = String::new();
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            for c in chars.by_ref() {
                if c == 'm' {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

pub fn render(sandbox: &Sandbox, cost: Option<f64>, args: &[&str]) -> String {
    let dir = sandbox.root().join("plain");
    std::fs::create_dir_all(&dir).unwrap();
    run(
        sandbox,
        &dir,
        &payload(cost, &dir.display().to_string()),
        args,
    )
    .0
}

pub fn git(sandbox: &Sandbox, dir: &Path, args: &[&str]) {
    let output = sandbox.output(
        Command::new("git")
            .args(args)
            .current_dir(dir)
            .env("GIT_CONFIG_GLOBAL", sandbox.root().join("gitconfig"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "test")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", "test")
            .env("GIT_COMMITTER_EMAIL", "test@example.com"),
    );
    assert!(output.status.success(), "git {args:?}: {output:?}");
}

/// A repository named `name` with one commit on main.
pub fn make_repo(sandbox: &Sandbox, name: &str) -> PathBuf {
    std::fs::write(
        sandbox.root().join("gitconfig"),
        "[init]\n\tdefaultBranch = main\n",
    )
    .unwrap();
    let repo = sandbox.root().join(name);
    std::fs::create_dir_all(&repo).unwrap();
    git(sandbox, &repo, &["init", "-q"]);
    std::fs::write(repo.join("tracked"), "a\n").unwrap();
    git(sandbox, &repo, &["add", "tracked"]);
    git(sandbox, &repo, &["commit", "-qm", "initial"]);
    repo
}

pub fn render_in(sandbox: &Sandbox, dir: &Path) -> String {
    visible(
        &run(
            sandbox,
            dir,
            &payload(Some(0.0), &dir.display().to_string()),
            &[],
        )
        .0,
    )
}

/// What sits between the separator opening the git segment and the one
/// opening the context segment after it.
pub fn git_segment(line: &str) -> String {
    let after_dir = line.splitn(3, SEP).nth(2).unwrap_or_default();
    after_dir.split(SEP).next().unwrap_or_default().to_owned()
}
