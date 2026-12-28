//! The logic behind the `Dotfiles.Termux/Package` DSC resource, which keeps a
//! list of Termux packages installed. Running `dpkg-query` and `pkg` reaches
//! it through `effects::Effects`.

pub mod effects;
pub mod error;
pub mod event;
mod instance;
mod plan;
pub mod resource;

use std::collections::BTreeSet;

/// The format `installed` reads: one `name<TAB>status` line per package, the
/// status as dpkg abbreviates it.
pub const QUERY_FORMAT: &str = "${Package}\t${db:Status-Abbrev}\n";

/// The packages `dpkg-query` reports installed, from its output in
/// `QUERY_FORMAT`. A package dpkg has never heard of gets no line at all.
#[must_use]
pub fn installed(output: &str) -> BTreeSet<String> {
    output
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .filter(|(_, status)| status.starts_with("ii"))
        .map(|(name, _)| name.to_owned())
        .collect()
}

/// The packages of `wanted` that aren't `installed`, in `wanted`'s order.
#[must_use]
pub fn missing(wanted: &[String], installed: &BTreeSet<String>) -> Vec<String> {
    wanted
        .iter()
        .filter(|name| !installed.contains(*name))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{installed, missing};
    use std::collections::BTreeSet;

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|&name| name.to_owned()).collect()
    }

    #[test]
    fn reads_an_installed_package() {
        assert_eq!(
            installed("proot\tii \n"),
            BTreeSet::from(["proot".to_owned()])
        );
    }

    #[test]
    fn skips_a_package_removed_with_its_config_left() {
        assert_eq!(installed("proot\trc \n"), BTreeSet::new());
    }

    #[test]
    fn skips_a_package_unpacked_but_not_configured() {
        assert_eq!(installed("proot\tiU \n"), BTreeSet::new());
    }

    #[test]
    fn reads_each_line() {
        assert_eq!(
            installed("glibc-repo\tii \nproot\tii \n"),
            BTreeSet::from(["glibc-repo".to_owned(), "proot".to_owned()])
        );
    }

    #[test]
    fn lists_what_is_not_installed() {
        let installed = BTreeSet::from(["proot".to_owned()]);
        assert_eq!(
            missing(&names(&["libicu-glibc", "proot"]), &installed),
            names(&["libicu-glibc"])
        );
    }

    #[test]
    fn lists_nothing_when_everything_is_installed() {
        let installed = BTreeSet::from(["proot".to_owned()]);
        assert_eq!(
            missing(&names(&["proot"]), &installed),
            Vec::<String>::new()
        );
    }
}
