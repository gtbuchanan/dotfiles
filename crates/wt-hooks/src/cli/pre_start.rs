//! `wt-hooks pre-start <worktree> <primary>`: worktrunk's blocking hook for a
//! fresh worktree. It mirrors the primary worktree's untracked per-checkout
//! files and Visual Studio state, so the worktree is usable the moment
//! creation returns.
//!
//! Trust in the worktree's mise config is left to mise, which extends the
//! main checkout's trust to its worktrees. A file that fails to copy is
//! reported and skipped, since worktrunk reports a failing hook as a failed
//! creation.

use super::{program, stdout};
use dotfiles_wt_hooks::pre_start::{mirrored, visual_studio_state};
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

/// Prepares `worktree` from `primary`.
pub fn run(worktree: &Path, primary: &Path) {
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
}
