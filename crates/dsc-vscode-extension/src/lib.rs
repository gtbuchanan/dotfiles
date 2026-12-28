//! The decisions behind the `Dotfiles/VSCodeExtension` DSC resource, which
//! keeps a list of VS Code extensions installed, or absent. Reading what
//! `code` prints is pure here; running `code` reaches it through
//! `effects::Effects`.

pub mod effects;
pub mod error;
pub mod event;
#[cfg(test)]
mod fixtures;
mod instance;
mod plan;
pub mod resource;

use crate::error::Error;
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
pub type Unsettled = dotfiles_dsc_list::Unsettled<String>;

/// How far `installed` is from `extensions` under `exist`, by
/// `dotfiles_dsc_list::unsettled`'s rules. `installed` holds the extensions
/// lowercased, and is `None` where VS Code isn't on PATH, which leaves
/// nothing to uninstall.
///
/// # Errors
///
/// When `exist` asks for extensions and VS Code isn't on PATH.
pub fn unsettled(
    extensions: &[String],
    exist: bool,
    installed: Option<&BTreeSet<String>>,
) -> Result<Unsettled, Error> {
    if exist && installed.is_none() {
        return Err(Error::NoCode);
    }
    Ok(dotfiles_dsc_list::unsettled(
        extensions,
        exist,
        String::as_str,
        |id| installed.is_some_and(|installed| installed.contains(&id.to_lowercase())),
    ))
}

/// The arguments to `code` that settle `unsettled`, all in one run.
#[must_use]
pub fn settle_args(unsettled: &Unsettled) -> Vec<String> {
    let flag = match unsettled {
        Unsettled::Missing(_) => "--install-extension",
        Unsettled::Present(_) => "--uninstall-extension",
    };
    unsettled
        .items()
        .iter()
        .flat_map(|id| [flag.to_owned(), id.clone()])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Unsettled, installed, settle_args, unsettled};
    use crate::error::Error;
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
            )
            .ok(),
            Some(Unsettled::Missing(ids(&["redhat.vscode-yaml"])))
        );
    }

    #[test]
    fn lists_no_extension_installed_under_other_casing() {
        assert_eq!(
            unsettled(
                &ids(&["DavidAnson.vscode-markdownlint"]),
                true,
                Some(&set(&["davidanson.vscode-markdownlint"]))
            )
            .ok(),
            Some(Unsettled::Missing(Vec::new()))
        );
    }

    #[test]
    fn refuses_a_wanted_list_without_vs_code() {
        assert!(matches!(
            unsettled(&ids(&["a.a"]), true, None),
            Err(Error::NoCode)
        ));
    }

    #[test]
    fn lists_an_absent_extension_that_is_installed() {
        assert_eq!(
            unsettled(
                &ids(&["redhat.vscode-yaml"]),
                false,
                Some(&set(&["redhat.vscode-yaml"]))
            )
            .ok(),
            Some(Unsettled::Present(ids(&["redhat.vscode-yaml"])))
        );
    }

    #[test]
    fn lists_an_absent_extension_installed_under_other_casing() {
        assert_eq!(
            unsettled(
                &ids(&["DavidAnson.vscode-markdownlint"]),
                false,
                Some(&set(&["davidanson.vscode-markdownlint"]))
            )
            .ok(),
            Some(Unsettled::Present(ids(&["DavidAnson.vscode-markdownlint"])))
        );
    }

    #[test]
    fn lists_no_absent_extension_that_is_not_installed() {
        assert_eq!(
            unsettled(
                &ids(&["redhat.vscode-yaml"]),
                false,
                Some(&set(&["vitest.explorer"]))
            )
            .ok(),
            Some(Unsettled::Present(Vec::new()))
        );
    }

    #[test]
    fn settles_an_absent_list_without_vs_code() {
        assert_eq!(
            unsettled(&ids(&["a.a"]), false, None).ok(),
            Some(Unsettled::Present(Vec::new()))
        );
    }

    #[test]
    fn installs_every_missing_extension_in_one_run() {
        assert_eq!(
            settle_args(&Unsettled::Missing(ids(&["a.a", "b.b"]))),
            ["--install-extension", "a.a", "--install-extension", "b.b"]
        );
    }

    #[test]
    fn uninstalls_every_present_extension_in_one_run() {
        assert_eq!(
            settle_args(&Unsettled::Present(ids(&["a.a", "b.b"]))),
            [
                "--uninstall-extension",
                "a.a",
                "--uninstall-extension",
                "b.b"
            ]
        );
    }
}
