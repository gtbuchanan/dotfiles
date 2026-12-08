//! The repository state the git segment shows.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// An operation the repository is partway through.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Operation {
    /// A rebase, with its step and step count where git records them.
    Rebase {
        step: String,
        total: String,
    },
    Merge,
    CherryPick,
    Revert,
}

/// What `git status --porcelain=v2 --branch --show-stash` reports.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Counts {
    pub branch: String,
    pub staged: u32,
    pub modified: u32,
    pub untracked: u32,
    pub ahead: u32,
    pub behind: u32,
    pub stash: u32,
}

/// Everything the git segment shows about the repository at the cwd.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Status {
    pub counts: Counts,
    pub operation: Option<Operation>,
    pub is_linked_worktree: bool,
}

/// Parses porcelain v2 status output. A changed path's XY field gives the
/// index against HEAD, then the working tree against the index, with `.` for
/// unchanged; an unmerged path counts as both.
#[must_use]
pub fn parse_porcelain(output: &str) -> Counts {
    let mut counts = Counts::default();
    for line in output.lines() {
        if let Some(head) = line.strip_prefix("# branch.head ") {
            head.clone_into(&mut counts.branch);
        } else if let Some(ab) = line.strip_prefix("# branch.ab ") {
            let mut parts = ab.split(' ');
            counts.ahead = number(parts.next().and_then(|part| part.strip_prefix('+')));
            counts.behind = number(parts.next().and_then(|part| part.strip_prefix('-')));
        } else if let Some(stash) = line.strip_prefix("# stash ") {
            counts.stash = number(Some(stash));
        } else if line.starts_with("1 ") || line.starts_with("2 ") {
            let xy = line.as_bytes();
            counts.staged += u32::from(xy.get(2).is_some_and(|&x| x != b'.'));
            counts.modified += u32::from(xy.get(3).is_some_and(|&y| y != b'.'));
        } else if line.starts_with("u ") {
            counts.staged += 1;
            counts.modified += 1;
        } else if line.starts_with("? ") {
            counts.untracked += 1;
        }
    }
    if counts.branch.is_empty() || counts.branch == "(detached)" {
        "HEAD".clone_into(&mut counts.branch);
    }
    counts
}

fn number(text: Option<&str>) -> u32 {
    text.and_then(|text| text.parse().ok()).unwrap_or(0)
}

fn first_line(path: &Path) -> String {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| text.lines().next().map(str::to_owned))
        .unwrap_or_default()
}

/// The operation the repository whose git directory is `git_dir` is
/// partway through, from the files git keeps there while it lasts.
#[must_use]
pub fn operation(git_dir: &Path) -> Option<Operation> {
    let rebase = |dir: &str, step: &str, total: &str| {
        let dir = git_dir.join(dir);
        dir.is_dir().then(|| Operation::Rebase {
            step: first_line(&dir.join(step)),
            total: first_line(&dir.join(total)),
        })
    };
    rebase("rebase-merge", "msgnum", "end")
        .or_else(|| rebase("rebase-apply", "next", "last"))
        .or_else(|| {
            git_dir
                .join("MERGE_HEAD")
                .is_file()
                .then_some(Operation::Merge)
        })
        .or_else(|| {
            git_dir
                .join("CHERRY_PICK_HEAD")
                .is_file()
                .then_some(Operation::CherryPick)
        })
        .or_else(|| {
            git_dir
                .join("REVERT_HEAD")
                .is_file()
                .then_some(Operation::Revert)
        })
}

fn git(cwd: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new("git")
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The status of the repository at `cwd`, or `None` outside one. Two git
/// processes: one for the git directories, one status call for the rest.
/// `--no-optional-locks` because this runs unbidden beside whatever git the
/// user is running, and must not take the index lock from it.
#[must_use]
pub fn collect(cwd: &Path) -> Option<Status> {
    /* Absolute paths both, since from a subdirectory git prints the git
     * directory absolute and the common one relative, which never match. */
    let paths = git(
        cwd,
        &[
            "rev-parse",
            "--path-format=absolute",
            "--git-dir",
            "--git-common-dir",
        ],
    )?;
    let mut paths = paths.lines().map(PathBuf::from);
    let git_dir = paths.next().unwrap_or_else(|| PathBuf::from(".git"));
    let common_dir = paths.next().unwrap_or_else(|| git_dir.clone());
    let status = git(
        cwd,
        &[
            "--no-optional-locks",
            "status",
            "--porcelain=v2",
            "--branch",
            "--show-stash",
            "--untracked-files=all",
        ],
    )
    .unwrap_or_default();
    Some(Status {
        counts: parse_porcelain(&status),
        operation: operation(&git_dir),
        is_linked_worktree: git_dir != common_dir,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_each_kind_of_change() {
        let counts = parse_porcelain(
            "# branch.oid 0123\n# branch.head feature\n# branch.upstream base\n\
             # branch.ab +2 -3\n# stash 4\n\
             1 M. N... 100644 100644 100644 a b staged\n\
             1 .M N... 100644 100644 100644 a b modified\n\
             1 MM N... 100644 100644 100644 a b both\n\
             2 R. N... 100644 100644 100644 a b R100 renamed\told\n\
             u UU N... 100644 100644 100644 100644 a b c conflicted\n\
             ? untracked\n",
        );

        assert_eq!(
            counts,
            Counts {
                branch: "feature".into(),
                staged: 4,
                modified: 3,
                untracked: 1,
                ahead: 2,
                behind: 3,
                stash: 4,
            },
        );
    }

    #[test]
    fn reads_a_detached_head_as_head() {
        assert_eq!(parse_porcelain("# branch.head (detached)\n").branch, "HEAD");
    }
}
