//! What `set` decides about an instance, as pure functions of the packages
//! missing: what to ask pkg for, and whether it installed them all.

use crate::error::Error;

/// The pkg arguments that install `missing`, or none when nothing is.
pub(crate) fn install_args(missing: &[String]) -> Option<Vec<String>> {
    (!missing.is_empty()).then(|| {
        ["install", "-y"]
            .into_iter()
            .map(str::to_owned)
            .chain(missing.iter().cloned())
            .collect()
    })
}

/// Rejects `left`, the packages still missing once `set` ran pkg, unless
/// there are none.
///
/// # Errors
///
/// Naming each package left missing.
pub(crate) fn verify(left: &[String]) -> Result<(), Error> {
    if left.is_empty() {
        Ok(())
    } else {
        Err(Error::StillMissing {
            packages: left.to_vec(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|&name| name.to_owned()).collect()
    }

    #[test]
    fn installs_nothing_when_nothing_is_missing() {
        assert_eq!(install_args(&[]), None);
    }

    #[test]
    fn installs_every_missing_package_without_asking() {
        assert_eq!(
            install_args(&names(&["proot", "libicu-glibc"])),
            Some(names(&["install", "-y", "proot", "libicu-glibc"]))
        );
    }

    #[test]
    fn accepts_an_install_leaving_nothing_missing() {
        assert_eq!(verify(&[]), Ok(()));
    }

    #[test]
    fn rejects_an_install_leaving_packages_missing() {
        assert_eq!(
            verify(&names(&["proot", "libicu-glibc"])),
            Err(Error::StillMissing {
                packages: names(&["proot", "libicu-glibc"])
            })
        );
    }
}
