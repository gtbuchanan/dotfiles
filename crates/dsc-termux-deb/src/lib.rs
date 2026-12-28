//! The logic behind the `Dotfiles.Termux/Deb` DSC resource, which keeps one
//! package installed from a local `.deb` at a pinned version. Running
//! `dpkg-query` and `apt-get` reaches it through `effects::Effects`.

pub mod effects;
pub mod error;
mod instance;
mod plan;
pub mod resource;

use crate::error::Error;
use std::ffi::OsString;
use std::path::Path;

/// The apt-get commands, in order, that install the `.deb` at `path`, each as
/// its arguments.
///
/// # Errors
///
/// When `path` is relative, which apt-get would read against whatever
/// directory dsc runs it from.
pub fn install_commands(path: &Path) -> Result<Vec<Vec<OsString>>, Error> {
    if !path.is_absolute() {
        return Err(Error::RelativePath {
            path: path.to_owned(),
        });
    }
    /*
     * The lists may predate a dependency's current version, which the mirror
     * then no longer serves; nothing else refreshes them once every
     * dependency is installed.
     */
    let update = vec![OsString::from("update")];
    /*
     * A pin moved back is still the desired state, so apt may downgrade. A
     * conffile edited by hand stops dpkg at a prompt nothing answers, so the
     * edit is kept instead.
     */
    let mut install: Vec<OsString> = [
        "install",
        "-y",
        "--allow-downgrades",
        "-o",
        "Dpkg::Options::=--force-confdef",
        "-o",
        "Dpkg::Options::=--force-confold",
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    install.push(path.into());
    Ok(vec![update, install])
}

/// The format `installed_version` reads: one `version<TAB>status` line per
/// record dpkg knows of the package, the status as dpkg abbreviates it.
pub const QUERY_FORMAT: &str = "${Version}\t${db:Status-Abbrev}\n";

/// The version `dpkg-query` reports installed, from its output in
/// `QUERY_FORMAT`, or `None` when the package isn't installed and configured.
/// dpkg prints nothing for a package it has never heard of.
#[must_use]
pub fn installed_version(output: &str) -> Option<String> {
    output
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .find(|(_, status)| is_installed(status))
        .map(|(version, _)| version.to_owned())
}

/// Whether a `${db:Status-Abbrev}` reads installed and configured. Its first
/// letter is the action asked for, such as `h` for a hold, so only the second
/// says what is installed, and a third other than a space is an error flag.
fn is_installed(status: &str) -> bool {
    let mut letters = status.chars().skip(1);
    letters.next() == Some('i') && letters.next() == Some(' ')
}

#[cfg(test)]
mod tests {
    use super::{install_commands, installed_version};
    use crate::error::Error;
    use std::ffi::OsString;
    use std::path::Path;

    fn args(args: &[&str]) -> Vec<OsString> {
        args.iter().map(OsString::from).collect()
    }

    #[test]
    fn refreshes_the_lists_then_installs_the_deb() {
        // Absolute on every OS the suite runs on; Windows needs a drive.
        let deb = std::env::temp_dir().join("claude-code-termux.deb");
        let mut install = args(&[
            "install",
            "-y",
            "--allow-downgrades",
            "-o",
            "Dpkg::Options::=--force-confdef",
            "-o",
            "Dpkg::Options::=--force-confold",
        ]);
        install.push(deb.clone().into());
        assert_eq!(
            install_commands(&deb).ok(),
            Some(vec![args(&["update"]), install])
        );
    }

    #[test]
    fn refuses_a_relative_path() {
        assert!(matches!(
            install_commands(Path::new("claude-code-termux.deb")),
            Err(Error::RelativePath { path }) if path == Path::new("claude-code-termux.deb")
        ));
    }

    #[test]
    fn reads_the_installed_version() {
        assert_eq!(
            installed_version("2026.12.12\tii "),
            Some("2026.12.12".to_owned())
        );
    }

    #[test]
    fn reads_the_version_of_a_held_package() {
        assert_eq!(
            installed_version("2026.12.12\thi \n"),
            Some("2026.12.12".to_owned())
        );
    }

    #[test]
    fn reads_nothing_for_a_package_dpkg_flags_as_needing_reinstall() {
        assert_eq!(installed_version("2026.12.12\tiiR\n"), None);
    }

    #[test]
    fn reads_the_installed_record_among_several() {
        assert_eq!(
            installed_version("2026.12.12\trc \n2026.12.123\tii \n"),
            Some("2026.12.123".to_owned())
        );
    }

    #[test]
    fn reads_nothing_for_an_unknown_package() {
        assert_eq!(installed_version(""), None);
    }

    #[test]
    fn reads_nothing_for_a_package_removed_with_its_config_left() {
        assert_eq!(installed_version("2026.12.12\trc "), None);
    }

    #[test]
    fn reads_nothing_for_a_package_unpacked_but_not_configured() {
        assert_eq!(installed_version("2026.12.12\tiU "), None);
    }
}
