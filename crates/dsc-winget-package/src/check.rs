//! Whether winget holds a package installed: from one `winget export`,
//! or from `winget list` for a package the export misses.

use crate::error::Error;
use serde::Deserialize;
use std::collections::BTreeSet;

/// What `winget export` writes: the installed packages, by source.
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Export {
    sources: Vec<Source>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Source {
    packages: Vec<Exported>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Exported {
    package_identifier: String,
}

/// The installed packages `winget export` lists, from the JSON it wrote,
/// lowercased: winget matches package IDs without regard to case.
///
/// # Errors
///
/// When the JSON isn't an export winget wrote in a shape this module knows.
pub fn exported(json: &str) -> Result<BTreeSet<String>, serde_json::Error> {
    let export: Export = serde_json::from_str(json)?;
    Ok(export
        .sources
        .into_iter()
        .flat_map(|source| source.packages)
        .map(|package| package.package_identifier.to_lowercase())
        .collect())
}

/// The exit code `winget list` gives when nothing installed matches,
/// `APPINSTALLER_CLI_ERROR_NO_APPLICATIONS_FOUND` (`0x8A150014`).
const NOTHING_INSTALLED: u32 = 0x8A15_0014;

/// Whether `winget list --id <id> --exact` found the package installed, from
/// its exit `code`: 0 when it did, `0x8A150014` when it didn't.
///
/// # Errors
///
/// When winget exited with any other code, or with none, carrying what it
/// printed.
pub fn listed(code: Option<i32>, printed: &str) -> Result<bool, Error> {
    let printed = printed.trim().to_owned();
    match code.map(i32::cast_unsigned) {
        Some(0) => Ok(true),
        Some(NOTHING_INSTALLED) => Ok(false),
        Some(code) => Err(Error::ListFailed { code, printed }),
        None => Err(Error::ListKilled { printed }),
    }
}

/// Whether `id` is installed: from `exported` where it lists the ID, else
/// from `list`, which runs `winget list` for that one package. An export
/// lists each package under the ID winget matched it to, which can differ
/// from the one a document names (`OpenJS.NodeJS.LTS` installed as
/// `OpenJS.NodeJS.24`), and lists no Store package at all, so a miss there
/// proves nothing until winget is asked.
///
/// # Errors
///
/// When `list` fails.
pub fn installed<E>(
    id: &str,
    exported: Option<&BTreeSet<String>>,
    list: impl FnOnce(&str) -> Result<bool, E>,
) -> Result<bool, E> {
    if exported.is_some_and(|exported| exported.contains(&id.to_lowercase())) {
        return Ok(true);
    }
    list(id)
}

#[cfg(test)]
mod tests {
    use super::{exported, installed, listed};
    use crate::error::Error;
    use std::cell::Cell;
    use std::collections::BTreeSet;

    fn set(ids: &[&str]) -> BTreeSet<String> {
        ids.iter().map(|&id| id.to_owned()).collect()
    }

    /* The shape `winget export` writes, trimmed to two sources. */
    const EXPORT: &str = r#"{
      "$schema": "https://aka.ms/winget-packages.schema.2.0.json",
      "CreationDate": "2026-12-21T15:07:35.519-00:00",
      "Sources": [
        {
          "Packages": [{"PackageIdentifier": "7zip.7zip"}, {"PackageIdentifier": "Git.Git"}],
          "SourceDetails": {"Name": "winget", "Type": "Microsoft.PreIndexed.Package"}
        },
        {
          "Packages": [{"PackageIdentifier": "Other.Tool"}],
          "SourceDetails": {"Name": "other", "Type": "Microsoft.Rest"}
        }
      ],
      "WinGetVersion": "1.30.320"
    }"#;

    #[test]
    fn lists_every_exported_package_lowercased() {
        assert_eq!(
            exported(EXPORT).ok(),
            Some(set(&["7zip.7zip", "git.git", "other.tool"]))
        );
    }

    #[test]
    fn refuses_an_export_in_another_shape() {
        assert!(exported(r#"{"Sources": [{"Packages": [{"Id": "7zip.7zip"}]}]}"#).is_err());
    }

    #[test]
    fn finds_a_package_winget_lists() {
        assert_eq!(listed(Some(0), "").ok(), Some(true));
    }

    #[test]
    fn finds_no_package_winget_has_none_installed_matching() {
        assert_eq!(
            listed(Some(0x8A15_0014_u32.cast_signed()), "").ok(),
            Some(false)
        );
    }

    #[test]
    fn fails_on_any_other_exit_code() {
        assert!(matches!(
            listed(Some(1), "boom\n"),
            Err(Error::ListFailed { code, printed }) if code == 1 && printed == "boom"
        ));
    }

    #[test]
    fn fails_when_winget_was_killed() {
        assert!(matches!(
            listed(None, "boom\n"),
            Err(Error::ListKilled { printed }) if printed == "boom"
        ));
    }

    #[test]
    fn takes_a_package_the_export_lists_as_installed() {
        assert_eq!(
            installed("Git.Git", Some(&set(&["git.git"])), |_| Ok::<_, Error>(
                false
            ))
            .ok(),
            Some(true)
        );
    }

    #[test]
    fn does_not_ask_winget_about_a_package_the_export_lists() {
        let asked = Cell::new(false);

        let _ = installed("Git.Git", Some(&set(&["git.git"])), |_| {
            asked.set(true);
            Ok::<_, Error>(false)
        });

        assert!(!asked.get());
    }

    #[test]
    fn asks_winget_about_a_package_the_export_misses() {
        assert_eq!(
            installed(
                "OpenJS.NodeJS.LTS",
                Some(&set(&["openjs.nodejs.24"])),
                |id| { Ok::<_, Error>(id == "OpenJS.NodeJS.LTS") }
            )
            .ok(),
            Some(true)
        );
    }

    #[test]
    fn asks_winget_about_every_package_without_an_export() {
        assert_eq!(
            installed("Git.Git", None, |id| Ok::<_, Error>(id == "Git.Git")).ok(),
            Some(true)
        );
    }
}
