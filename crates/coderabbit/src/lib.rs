//! Windows' `coderabbit`: runs the CLI installed inside WSL, which has no
//! Windows build.

use std::ffi::{OsStr, OsString};

/// The repository the caller is in, as git reports it on the Windows side.
#[derive(Debug, PartialEq, Eq)]
pub enum Repo {
    /// Not inside a work tree, so the CLI finds nothing to hand over.
    Outside,
    /// Inside a work tree.
    Inside {
        git_dir: OsString,
        work_tree: OsString,
    },
}

/// Reads `git rev-parse --show-toplevel --absolute-git-dir` output: the work
/// tree on one line, the git dir on the next. Anything else, such as the
/// empty output of a failed rev-parse, is outside a work tree.
#[must_use]
pub fn repo(rev_parse: &[u8]) -> Repo {
    let text = String::from_utf8_lossy(rev_parse);
    let mut lines = text.lines();
    match (lines.next(), lines.next()) {
        (Some(work_tree), Some(git_dir)) => Repo::Inside {
            git_dir: git_dir.into(),
            work_tree: work_tree.into(),
        },
        _ => Repo::Outside,
    }
}

/* `wsl.exe` without `--exec` joins its arguments into a line for the Linux
 * shell, which splits them again. `--exec` hands them to the process as they
 * are, so a shell runs only this fixed script, which finds the CLI under the
 * WSL user's home and passes the arguments on as "$@". The "sh" after it is
 * the script's $0. */
const LAUNCH: &str = r#"exec "$HOME/.local/bin/coderabbit" "$@""#;

/// The arguments for `wsl.exe` that run the CLI with `args`.
#[must_use]
pub fn wsl_args(args: impl IntoIterator<Item = OsString>) -> Vec<OsString> {
    ["--exec", "sh", "-c", LAUNCH, "sh"]
        .into_iter()
        .map(OsString::from)
        .chain(args)
        .collect()
}

/* `/p` has WSL translate each path from Windows form to Linux form as the
 * process starts. */
const SHARED: &str = "GIT_DIR/p:GIT_WORK_TREE/p";

/// The variables to set on `wsl.exe`, given the caller's `WSLENV`: the
/// repository's paths, shared with WSL beside whatever the caller already
/// shares.
#[must_use]
pub fn environment(repo: &Repo, wslenv: Option<&OsStr>) -> Vec<(OsString, OsString)> {
    match repo {
        Repo::Outside => Vec::new(),
        Repo::Inside { git_dir, work_tree } => {
            let shared = match wslenv.filter(|value| !value.is_empty()) {
                Some(caller) => [caller, OsStr::new(SHARED)].join(OsStr::new(":")),
                None => SHARED.into(),
            };
            vec![
                ("GIT_DIR".into(), git_dir.clone()),
                ("GIT_WORK_TREE".into(), work_tree.clone()),
                ("WSLENV".into(), shared),
            ]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn os(values: &[&str]) -> Vec<OsString> {
        values.iter().map(OsString::from).collect()
    }

    fn pairs(values: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
        values
            .iter()
            .map(|(name, value)| (OsString::from(name), OsString::from(value)))
            .collect()
    }

    fn inside() -> Repo {
        Repo::Inside {
            git_dir: OsString::from("C:/src/app/.git/worktrees/feature"),
            work_tree: OsString::from("C:/src/app.feature"),
        }
    }

    #[test]
    fn reads_the_work_tree_and_git_dir_from_rev_parse() {
        assert_eq!(
            repo(b"C:/src/app.feature\nC:/src/app/.git/worktrees/feature\n"),
            inside()
        );
    }

    #[test]
    fn reads_rev_parse_lines_ending_in_crlf() {
        assert_eq!(
            repo(b"C:/src/app.feature\r\nC:/src/app/.git/worktrees/feature\r\n"),
            inside()
        );
    }

    // A failed rev-parse leaves its stdout empty.
    #[test]
    fn reads_empty_rev_parse_as_outside() {
        assert_eq!(repo(b""), Repo::Outside);
    }

    // Inside a .git directory there is a git dir but no work tree.
    #[test]
    fn reads_a_lone_line_as_outside() {
        assert_eq!(repo(b"C:/src/app/.git\n"), Repo::Outside);
    }

    #[test]
    fn runs_the_cli_from_the_wsl_home() {
        assert_eq!(
            wsl_args(Vec::new()),
            os(&[
                "--exec",
                "sh",
                "-c",
                r#"exec "$HOME/.local/bin/coderabbit" "$@""#,
                "sh",
            ])
        );
    }

    #[test]
    fn passes_arguments_through_as_positional_parameters() {
        assert_eq!(
            wsl_args(os(&["review", "a | b & \"c\""]))
                .into_iter()
                .skip(5)
                .collect::<Vec<_>>(),
            os(&["review", "a | b & \"c\""])
        );
    }

    #[test]
    fn hands_the_repo_over_as_translated_paths() {
        assert_eq!(
            environment(&inside(), None),
            pairs(&[
                ("GIT_DIR", "C:/src/app/.git/worktrees/feature"),
                ("GIT_WORK_TREE", "C:/src/app.feature"),
                ("WSLENV", "GIT_DIR/p:GIT_WORK_TREE/p"),
            ])
        );
    }

    fn wslenv(caller: &str) -> Option<OsString> {
        environment(&inside(), Some(OsStr::new(caller)))
            .into_iter()
            .find_map(|(name, value)| (name == "WSLENV").then_some(value))
    }

    #[test]
    fn keeps_the_variables_the_caller_shares_with_wsl() {
        assert_eq!(
            wslenv("USERPROFILE/p").as_deref(),
            Some(OsStr::new("USERPROFILE/p:GIT_DIR/p:GIT_WORK_TREE/p"))
        );
    }

    #[test]
    fn treats_an_empty_wslenv_as_unset() {
        assert_eq!(
            wslenv("").as_deref(),
            Some(OsStr::new("GIT_DIR/p:GIT_WORK_TREE/p"))
        );
    }

    #[test]
    fn sets_nothing_outside_a_repo() {
        assert_eq!(
            environment(&Repo::Outside, Some(OsStr::new("X"))),
            pairs(&[])
        );
    }
}
