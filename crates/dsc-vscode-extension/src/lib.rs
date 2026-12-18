//! The decisions behind the `Dotfiles/VSCodeExtension` DSC resource, which
//! keeps a list of VS Code extensions installed, or absent. Reading what
//! `code` prints is pure here; running `code` is the caller's concern.

use std::collections::BTreeSet;

/// The installed extensions, from the output of `code --list-extensions`,
/// lowercased: VS Code matches extension IDs without regard to case.
#[must_use]
pub fn installed(output: &str) -> BTreeSet<String> {
    output
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// The extensions of an instance that VS Code doesn't hold as the instance
/// asks, by the instance's `_exist`.
#[derive(Debug, PartialEq, Eq)]
pub enum Unsettled {
    /// Kept installed: the extensions not installed now.
    Missing(Vec<String>),
    /// Kept uninstalled: the extensions installed now.
    Present(Vec<String>),
}

/// How far `installed` is from `extensions` under `exist`, each extension
/// named once, in the list's order. `installed` is `None` where VS Code
/// isn't on PATH, which leaves nothing to uninstall.
///
/// # Errors
///
/// When `exist` asks for extensions and VS Code isn't on PATH.
pub fn unsettled(
    extensions: &[String],
    exist: bool,
    installed: Option<&BTreeSet<String>>,
) -> Result<Unsettled, String> {
    let none = BTreeSet::new();
    let installed = match (installed, exist) {
        (Some(installed), _) => installed,
        (None, false) => &none,
        (None, true) => return Err("couldn't find code on PATH".to_owned()),
    };
    let mut seen = BTreeSet::new();
    let off: Vec<String> = extensions
        .iter()
        .filter(|id| {
            let id = id.to_lowercase();
            installed.contains(&id) != exist && seen.insert(id)
        })
        .cloned()
        .collect();
    Ok(if exist {
        Unsettled::Missing(off)
    } else {
        Unsettled::Present(off)
    })
}

impl Unsettled {
    fn ids(&self) -> &[String] {
        match self {
            Unsettled::Missing(ids) | Unsettled::Present(ids) => ids,
        }
    }

    /// Whether VS Code holds the instance as it asks.
    #[must_use]
    pub fn is_settled(&self) -> bool {
        self.ids().is_empty()
    }

    /// The `_exist` to report: true unless the instance keeps its
    /// extensions uninstalled and none is installed.
    #[must_use]
    pub fn exist(&self) -> bool {
        match self {
            Unsettled::Missing(_) => true,
            Unsettled::Present(ids) => !ids.is_empty(),
        }
    }

    /// The arguments to `code` that settle these extensions, all in one run.
    #[must_use]
    pub fn settle_args(&self) -> Vec<String> {
        let flag = match self {
            Unsettled::Missing(_) => "--install-extension",
            Unsettled::Present(_) => "--uninstall-extension",
        };
        self.ids()
            .iter()
            .flat_map(|id| [flag.to_owned(), id.clone()])
            .collect()
    }

    /// Where a `set` left extensions unsettled, the error that names them.
    #[must_use]
    pub fn leftover(&self) -> Option<String> {
        let state = match self {
            Unsettled::Missing(_) => "uninstalled",
            Unsettled::Present(_) => "installed",
        };
        (!self.is_settled()).then(|| format!("code left {} {state}", self.ids().join(" ")))
    }
}

/// The error for a `code` run with `args` that failed, carrying what it
/// printed. `code` reports some failures on stdout, so stdout stands in
/// where stderr is empty.
#[must_use]
pub fn failure(args: &[String], stdout: &str, stderr: &str) -> String {
    let printed = if stderr.trim().is_empty() {
        stdout
    } else {
        stderr
    };
    format!("code {} failed: {}", args.join(" "), printed.trim())
}

#[cfg(test)]
mod tests {
    use super::{Unsettled, failure, installed, unsettled};
    use std::collections::BTreeSet;

    fn ids(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|&id| id.to_owned()).collect()
    }

    fn set(ids: &[&str]) -> BTreeSet<String> {
        ids.iter().map(|&id| id.to_owned()).collect()
    }

    #[test]
    fn reads_one_extension_per_line() {
        assert_eq!(
            installed("davidanson.vscode-markdownlint\nredhat.vscode-yaml\n"),
            set(&["davidanson.vscode-markdownlint", "redhat.vscode-yaml"])
        );
    }

    #[test]
    fn reads_an_extension_lowercased() {
        assert_eq!(
            installed("DavidAnson.vscode-markdownlint\n"),
            set(&["davidanson.vscode-markdownlint"])
        );
    }

    #[test]
    fn reads_windows_line_endings() {
        assert_eq!(
            installed("redhat.vscode-yaml\r\n"),
            set(&["redhat.vscode-yaml"])
        );
    }

    #[test]
    fn reads_no_extensions_from_empty_output() {
        assert_eq!(installed(""), BTreeSet::new());
    }

    #[test]
    fn lists_an_extension_that_is_not_installed() {
        assert_eq!(
            unsettled(
                &ids(&["redhat.vscode-yaml"]),
                true,
                Some(&set(&["vitest.explorer"]))
            ),
            Ok(Unsettled::Missing(ids(&["redhat.vscode-yaml"])))
        );
    }

    #[test]
    fn lists_no_extension_installed_under_other_casing() {
        assert_eq!(
            unsettled(
                &ids(&["DavidAnson.vscode-markdownlint"]),
                true,
                Some(&set(&["davidanson.vscode-markdownlint"]))
            ),
            Ok(Unsettled::Missing(Vec::new()))
        );
    }

    #[test]
    fn keeps_the_wanted_order() {
        assert_eq!(
            unsettled(&ids(&["b.b", "a.a"]), true, Some(&BTreeSet::new())),
            Ok(Unsettled::Missing(ids(&["b.b", "a.a"])))
        );
    }

    #[test]
    fn lists_an_extension_repeated_under_other_casing_once() {
        assert_eq!(
            unsettled(&ids(&["A.a", "a.A"]), true, Some(&BTreeSet::new())),
            Ok(Unsettled::Missing(ids(&["A.a"])))
        );
    }

    #[test]
    fn refuses_a_wanted_list_without_vs_code() {
        assert!(unsettled(&ids(&["a.a"]), true, None).is_err());
    }

    #[test]
    fn lists_an_absent_extension_that_is_installed() {
        assert_eq!(
            unsettled(
                &ids(&["redhat.vscode-yaml"]),
                false,
                Some(&set(&["redhat.vscode-yaml"]))
            ),
            Ok(Unsettled::Present(ids(&["redhat.vscode-yaml"])))
        );
    }

    #[test]
    fn lists_an_absent_extension_installed_under_other_casing() {
        assert_eq!(
            unsettled(
                &ids(&["DavidAnson.vscode-markdownlint"]),
                false,
                Some(&set(&["davidanson.vscode-markdownlint"]))
            ),
            Ok(Unsettled::Present(ids(&["DavidAnson.vscode-markdownlint"])))
        );
    }

    #[test]
    fn lists_no_absent_extension_that_is_not_installed() {
        assert_eq!(
            unsettled(
                &ids(&["redhat.vscode-yaml"]),
                false,
                Some(&set(&["vitest.explorer"]))
            ),
            Ok(Unsettled::Present(Vec::new()))
        );
    }

    #[test]
    fn settles_an_absent_list_without_vs_code() {
        assert_eq!(
            unsettled(&ids(&["a.a"]), false, None),
            Ok(Unsettled::Present(Vec::new()))
        );
    }

    #[test]
    fn finds_an_empty_list_settled() {
        assert!(Unsettled::Present(Vec::new()).is_settled());
    }

    #[test]
    fn finds_a_listed_extension_unsettled() {
        assert!(!Unsettled::Missing(ids(&["a.a"])).is_settled());
    }

    #[test]
    fn reports_a_wanted_list_existing() {
        assert!(Unsettled::Missing(ids(&["a.a"])).exist());
    }

    #[test]
    fn reports_an_absent_list_existing_while_any_is_installed() {
        assert!(Unsettled::Present(ids(&["a.a"])).exist());
    }

    #[test]
    fn reports_an_absent_list_gone_once_none_is_installed() {
        assert!(!Unsettled::Present(Vec::new()).exist());
    }

    #[test]
    fn installs_every_missing_extension_in_one_run() {
        assert_eq!(
            Unsettled::Missing(ids(&["a.a", "b.b"])).settle_args(),
            ["--install-extension", "a.a", "--install-extension", "b.b"]
        );
    }

    #[test]
    fn uninstalls_every_present_extension_in_one_run() {
        assert_eq!(
            Unsettled::Present(ids(&["a.a", "b.b"])).settle_args(),
            [
                "--uninstall-extension",
                "a.a",
                "--uninstall-extension",
                "b.b"
            ]
        );
    }

    #[test]
    fn names_the_extensions_a_set_left_uninstalled() {
        assert_eq!(
            Unsettled::Missing(ids(&["a.a", "b.b"])).leftover(),
            Some("code left a.a b.b uninstalled".to_owned())
        );
    }

    #[test]
    fn names_the_extensions_a_set_left_installed() {
        assert_eq!(
            Unsettled::Present(ids(&["a.a"])).leftover(),
            Some("code left a.a installed".to_owned())
        );
    }

    #[test]
    fn reports_nothing_left_after_a_settled_set() {
        assert_eq!(Unsettled::Missing(Vec::new()).leftover(), None);
    }

    #[test]
    fn carries_stderr_into_a_failure() {
        assert_eq!(
            failure(&ids(&["--list-extensions"]), "", "boom\n"),
            "code --list-extensions failed: boom"
        );
    }

    #[test]
    fn carries_stdout_into_a_failure_without_stderr() {
        assert_eq!(
            failure(
                &ids(&["--install-extension", "bad.id"]),
                "Extension 'bad.id' not found.\n",
                ""
            ),
            "code --install-extension bad.id failed: Extension 'bad.id' not found."
        );
    }
}
