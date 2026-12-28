//! What `set` decides about an instance, as pure functions of the version
//! installed: which apt-get commands to run, and whether they left the
//! pinned version.

use crate::error::Error;
use crate::install_commands;
use crate::instance::Instance;
use std::ffi::OsString;

/// Whether `installed`, the version installed now, is `instance`'s pin.
pub(crate) fn in_desired_state(instance: &Instance, installed: Option<&str>) -> bool {
    installed == Some(instance.version.as_str())
}

/// The apt-get commands `set` runs, in order, with `installed` the version
/// installed now: none when it's the pin.
///
/// # Errors
///
/// When the `.deb` must be installed and its path is relative.
pub(crate) fn steps(
    instance: &Instance,
    installed: Option<&str>,
) -> Result<Vec<Vec<OsString>>, Error> {
    if in_desired_state(instance, installed) {
        Ok(Vec::new())
    } else {
        install_commands(&instance.path)
    }
}

/// Rejects `after`, the version installed once `set` ran its steps, unless
/// it's the pin.
///
/// # Errors
///
/// Naming the version the install left.
pub(crate) fn verify(instance: &Instance, after: Option<&str>) -> Result<(), Error> {
    if in_desired_state(instance, after) {
        Ok(())
    } else {
        Err(Error::WrongVersion {
            path: instance.path.clone(),
            package: instance.package.clone(),
            installed: after.map(str::to_owned),
            wanted: instance.version.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instance::fixtures::{instance, relative};

    #[test]
    fn runs_nothing_when_the_pin_is_installed() {
        assert_eq!(steps(&instance(), Some("1.0.0")).ok(), Some(Vec::new()));
    }

    /// The argument the last of `steps` ends on.
    fn installs(steps: &[Vec<OsString>]) -> Option<&OsString> {
        steps.last().and_then(|args| args.last())
    }

    #[test]
    fn installs_the_deb_when_another_version_is_installed() {
        let instance = instance();
        let steps = steps(&instance, Some("0.9.0")).expect("steps");
        assert_eq!(installs(&steps), Some(&instance.path.into_os_string()));
    }

    #[test]
    fn installs_the_deb_when_nothing_is_installed() {
        let instance = instance();
        let steps = steps(&instance, None).expect("steps");
        assert_eq!(installs(&steps), Some(&instance.path.into_os_string()));
    }

    #[test]
    fn leaves_a_relative_path_alone_while_the_pin_is_installed() {
        assert_eq!(steps(&relative(), Some("1.0.0")).ok(), Some(Vec::new()));
    }

    #[test]
    fn accepts_an_install_that_left_the_pin() {
        assert!(verify(&instance(), Some("1.0.0")).is_ok());
    }

    #[test]
    fn rejects_an_install_that_left_another_version() {
        let instance = instance();
        assert!(matches!(
            verify(&instance, Some("0.9.0")),
            Err(Error::WrongVersion {
                path,
                package,
                installed: Some(installed),
                wanted,
            }) if path == instance.path
                && package == "tool"
                && installed == "0.9.0"
                && wanted == "1.0.0"
        ));
    }
}
