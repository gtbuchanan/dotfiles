//! `wt-hooks post-start <worktree>`: worktrunk's background hook that runs a
//! fresh worktree's project setup, a mise `prepare` task where one exists and
//! a package-manager install otherwise. It runs once `pre-start` has mirrored
//! the per-checkout files.
//!
//! A fork's pull request gets no setup at all, since every step runs code
//! from its checkout: mise extends the main checkout's trust to it by path,
//! and install scripts never consult trust. Neither does a config left
//! untrusted. Both are reported on stderr, and the hook still exits 0: worktrunk reports a failing post-start hook as a failed
//! worktree creation, and the worktree is fine. Otherwise it exits with the
//! setup's status, or 127 when its program isn't on PATH, as a shell would.

use super::{program, stdout, succeeds};
use dotfiles_wt_hooks::post_start::{Mise, Setup, is_fork, plan};
use std::path::Path;

/// Runs the setup for `worktree`, returning the exit code.
pub fn run(worktree: &Path, pr: Option<&str>) -> i32 {
    if let Some(pr) = pr {
        let lookup = program("gh").and_then(|mut gh| {
            stdout(gh.current_dir(worktree).args(["pr", "view", pr]).args([
                "--json",
                "isCrossRepository",
                "--jq",
                ".isCrossRepository",
            ]))
        });
        if is_fork(lookup.as_deref()) {
            eprintln!("wt-hooks: pull request {pr} is a fork's, or gh couldn't tell.");
            eprintln!("wt-hooks: skipping project setup. Review it, then run the setup by hand.");
            return 0;
        }
    }
    let mise = || {
        let mut mise = program("mise")?;
        mise.arg("-C").arg(worktree);
        Some(mise)
    };
    /* `mise tasks info <name>` fails both for a missing task and for a config
     * mise can't read, which want opposite answers. `mise tasks ls` fails
     * only for the second, so it settles trust before any task lookup. */
    let state = match mise() {
        None => Mise::Absent,
        Some(mut mise) => {
            if succeeds(mise.args(["tasks", "ls"])) {
                Mise::Readable
            } else {
                Mise::Untrusted
            }
        }
    };
    let has_task =
        |task: &str| mise().is_some_and(|mut mise| succeeds(mise.args(["tasks", "info", task])));
    let (name, setup) = match plan(state, has_task, |file| worktree.join(file).is_file()) {
        Setup::Nothing => return 0,
        Setup::Refuse => {
            let shown = worktree.display();
            eprintln!("wt-hooks: {shown} has a mise config that is not trusted.");
            eprintln!("wt-hooks: skipping project setup. Review it, then run 'mise trust' there.");
            return 0;
        }
        Setup::Task(task) => (
            "mise",
            mise().map(|mut mise| {
                mise.args(["run", task]);
                mise
            }),
        ),
        Setup::Pnpm => (
            "pnpm",
            program("pnpm").map(|mut pnpm| {
                pnpm.arg("-C")
                    .arg(worktree)
                    .args(["install", "--frozen-lockfile"]);
                pnpm
            }),
        ),
        Setup::Npm => (
            "npm",
            program("npm").map(|mut npm| {
                npm.arg("--prefix").arg(worktree).arg("ci");
                npm
            }),
        ),
    };
    let Some(mut setup) = setup else {
        eprintln!("wt-hooks: {name}: not found");
        return 127;
    };
    match setup.status() {
        Ok(status) => status.code().unwrap_or(1),
        Err(error) => {
            eprintln!("wt-hooks: {name}: {error}");
            126
        }
    }
}
