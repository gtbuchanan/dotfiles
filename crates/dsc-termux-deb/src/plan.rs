//! What `set` decides about an instance, as pure functions of the version
//! installed: which apt-get commands to run, and whether they left the
//! pinned version.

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
) -> Result<Vec<Vec<OsString>>, String> {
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
pub(crate) fn verify(instance: &Instance, after: Option<&str>) -> Result<(), String> {
    if in_desired_state(instance, after) {
        Ok(())
    } else {
        Err(format!(
            "installing {} left {} at {}, not {}",
            instance.path.display(),
            instance.package,
            after.unwrap_or("nothing"),
            instance.version
        ))
    }
}
