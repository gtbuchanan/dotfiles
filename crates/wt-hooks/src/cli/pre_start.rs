//! `wt-hooks pre-start <worktree> <primary> [<pr>]`: worktrunk's blocking
//! hook for a fresh worktree. It mirrors the primary worktree's untracked
//! per-checkout files and Visual Studio state, then trusts the worktree's mise
//! config where that is safe, so `post-start` can read the config to pick its
//! setup. worktrunk passes an empty `<pr>` unless `wt switch pr:` created the
//! worktree.
//!
//! mise 2026.7.5 and later let a linked worktree inherit trust from the main
//! checkout, so trusting is a no-op for a repository already worked in. It
//! still matters for a fresh clone whose first act is `wt switch --create`.
//!
//! A file that fails to copy is reported and skipped, since worktrunk reports
//! a failing hook as a failed creation.

use super::{program, stdout};
use dotfiles_wt_hooks::pre_start::{
    has_mise_config, is_fork, mirrored, trusts, visual_studio_state,
};
use std::ffi::OsStr;
use std::path::Path;

/// Copies `relative` from `primary` to the same place under `worktree`.
fn copy(primary: &Path, worktree: &Path, relative: &Path) {
    let target = worktree.join(relative);
    let copied = target
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::copy(primary.join(relative), &target));
    if let Err(error) = copied {
        eprintln!("wt-hooks: {}: {error}", relative.display());
    }
}

/// Prepares `worktree` from `primary`, for the pull request `pr` if one
/// created it.
pub fn run(worktree: &Path, primary: &Path, pr: Option<&OsStr>) {
    /* `--directory` collapses an ignored directory (node_modules, dist) into
     * one entry, which the filter drops cheaply. */
    let listing = program("git").and_then(|mut git| {
        stdout(git.arg("-C").arg(primary).args([
            "ls-files",
            "--others",
            "--exclude-standard",
            "--ignored",
            "--directory",
        ]))
    });
    for relative in mirrored(&listing.unwrap_or_default()) {
        copy(primary, worktree, Path::new(relative));
    }
    for relative in visual_studio_state(primary) {
        copy(primary, worktree, &relative);
    }

    let origin = program("git")
        .and_then(|mut git| {
            stdout(
                git.arg("-C")
                    .arg(worktree)
                    .args(["remote", "get-url", "origin"]),
            )
        })
        .unwrap_or_default();
    let fork = || {
        pr.is_some_and(|pr| {
            let lookup = program("gh").and_then(|mut gh| {
                stdout(gh.current_dir(worktree).args(["pr", "view"]).arg(pr).args([
                    "--json",
                    "isCrossRepository",
                    "--jq",
                    ".isCrossRepository",
                ]))
            });
            is_fork(lookup.as_deref())
        })
    };
    if trusts(has_mise_config(worktree), origin.trim(), fork) {
        let _ =
            program("mise").and_then(|mut mise| stdout(mise.arg("-C").arg(worktree).arg("trust")));
    }
}
