//! What a render starts, and the cache that keeps it to nothing.

use crate::support::{make_repo, payload, run, run_command, statusline};
use gtbuchanan_test_utils::Sandbox;

/* The cache sits at a predictable path in the temp directory, so on a
 * shared /tmp another user can plant a symlink there; writing through it
 * would overwrite whatever it points at.
 */
#[test]
fn a_symlink_planted_at_the_cache_path_leaves_its_target_alone() {
    let sandbox = Sandbox::new();
    let repo = make_repo(&sandbox, "planted");
    let cwd = repo.display().to_string();
    let victim = sandbox.root().join("victim");
    std::fs::write(&victim, "precious\n").unwrap();
    std::os::unix::fs::symlink(
        &victim,
        sandbox
            .root()
            .join(dotfiles_statusline::cache::file_name(&cwd)),
    )
    .unwrap();

    run(&sandbox, &repo, &payload(Some(0.0), &cwd), &[]);

    assert_eq!(sandbox.read("victim").as_deref(), Some("precious\n"));
}

/// A git on PATH that logs each call before handing off to the real one.
fn logging_git(sandbox: &Sandbox) -> std::ffi::OsString {
    let real = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .map(|dir| dir.join("git"))
        .find(|candidate| candidate.is_file())
        .expect("a git on PATH");
    sandbox.stub(
        "shim/git",
        &format!(
            "printf '%s\\n' \"$*\" >>\"$SANDBOX/calls\"\nexec '{}' \"$@\"\n",
            real.display(),
        ),
    );
    sandbox.path_with("shim")
}

/* Claude Code renders many times a minute, and on Windows under endpoint
 * protection each process start can cost up to a second. */
#[test]
fn a_cold_render_starts_at_most_two_git_processes() {
    let sandbox = Sandbox::new();
    let repo = make_repo(&sandbox, "cost");
    let input = payload(Some(0.0), &repo.display().to_string());
    let path = logging_git(&sandbox);

    run_command(
        &sandbox,
        statusline(&sandbox, &repo, &[]).env("PATH", path),
        &input,
    );

    let calls = sandbox.read("calls").unwrap_or_default();
    assert!(calls.lines().count() <= 2, "{calls}");
}

/* The test writes the warm entry itself rather than leaving it to a cold
 * render, whose git processes can outlast the entry's few seconds of
 * freshness on a loaded machine. */
#[test]
fn a_warm_render_starts_no_git_process() {
    let sandbox = Sandbox::new();
    let repo = make_repo(&sandbox, "warm");
    let cwd = repo.display().to_string();
    let input = payload(Some(0.0), &cwd);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let status = dotfiles_statusline::git::Status {
        counts: dotfiles_statusline::git::Counts::default(),
        operation: None,
        is_linked_worktree: false,
    };
    std::fs::write(
        sandbox
            .root()
            .join(dotfiles_statusline::cache::file_name(&cwd)),
        dotfiles_statusline::cache::encode(now, Some(&status)),
    )
    .unwrap();
    let path = logging_git(&sandbox);

    run_command(
        &sandbox,
        statusline(&sandbox, &repo, &[]).env("PATH", path),
        &input,
    );

    assert_eq!(sandbox.read("calls"), None);
}
