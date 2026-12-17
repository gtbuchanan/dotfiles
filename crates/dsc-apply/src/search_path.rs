//! The PATH `dsc-apply` hands `dsc`.

use std::path::{Path, PathBuf};

/// The directories `dsc` searches, in order: its own directory, then
/// `resources`, then the first directory of `inherited` that `holds` each of
/// `required`. Every other directory of `inherited` is left out.
///
/// dsc scans each PATH directory for manifests, and registers a resource or
/// discovery extension only when the executable it names resolves on PATH, so
/// whatever PATH holds costs discovery time on every run.
pub fn search_path(
    dsc: Option<&Path>,
    resources: Option<&Path>,
    inherited: &[PathBuf],
    required: &[&str],
    holds: impl Fn(&Path, &str) -> bool,
) -> Vec<PathBuf> {
    let mut unresolved = required.to_vec();
    let kept = inherited.iter().filter(|dir| {
        let before = unresolved.len();
        unresolved.retain(|name| !holds(dir, name));
        unresolved.len() < before
    });
    dsc.into_iter()
        .chain(resources)
        .map(Path::to_path_buf)
        .chain(kept.cloned())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::search_path;
    use std::path::{Path, PathBuf};

    /// `search_path` for a dsc in `tools/dsc`, with resources in
    /// `home/.local/bin`, when each `(directory, executable)` of `contents`
    /// exists.
    fn searched(inherited: &[&str], required: &[&str], contents: &[(&str, &str)]) -> Vec<PathBuf> {
        let inherited: Vec<PathBuf> = inherited.iter().map(PathBuf::from).collect();
        search_path(
            Some(Path::new("tools/dsc")),
            Some(Path::new("home/.local/bin")),
            &inherited,
            required,
            |dir, name| contents.contains(&(dir.to_str().unwrap(), name)),
        )
    }

    #[test]
    fn searches_dsc_s_own_directory_first() {
        assert_eq!(
            searched(&[], &[], &[]).first(),
            Some(&PathBuf::from("tools/dsc"))
        );
    }

    #[test]
    fn searches_the_resource_directory_second() {
        assert_eq!(
            searched(&[], &[], &[]).get(1),
            Some(&PathBuf::from("home/.local/bin"))
        );
    }

    #[test]
    fn keeps_the_directory_holding_a_required_executable() {
        let path = searched(&["bin", "openssh"], &["sshd"], &[("openssh", "sshd")]);

        assert_eq!(
            path,
            ["tools/dsc", "home/.local/bin", "openssh"].map(PathBuf::from)
        );
    }

    #[test]
    fn keeps_only_the_first_directory_holding_a_required_executable() {
        let path = searched(
            &["first", "second"],
            &["sshd"],
            &[("first", "sshd"), ("second", "sshd")],
        );

        assert_eq!(
            path,
            ["tools/dsc", "home/.local/bin", "first"].map(PathBuf::from)
        );
    }

    #[test]
    fn keeps_required_directories_in_inherited_order() {
        let path = searched(
            &["system", "openssh"],
            &["sshd", "sh"],
            &[("system", "sh"), ("openssh", "sshd")],
        );

        assert_eq!(
            path,
            ["tools/dsc", "home/.local/bin", "system", "openssh"].map(PathBuf::from)
        );
    }

    #[test]
    fn lists_a_directory_holding_two_required_executables_once() {
        let path = searched(
            &["prefix"],
            &["sh", "sshd"],
            &[("prefix", "sh"), ("prefix", "sshd")],
        );

        assert_eq!(
            path,
            ["tools/dsc", "home/.local/bin", "prefix"].map(PathBuf::from)
        );
    }

    #[test]
    fn leaves_out_a_directory_holding_no_required_executable() {
        let path = searched(&["powershell"], &["sshd"], &[("powershell", "pwsh")]);

        assert_eq!(path, ["tools/dsc", "home/.local/bin"].map(PathBuf::from));
    }
}
