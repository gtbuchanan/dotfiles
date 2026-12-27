//! The `Dotfiles/WinGetPackage` resource's decisions that the rest of the
//! library doesn't already hold.

use crate::{Package, Unsettled};

/// Whether `set` left winget as its instance asks, from how far it is after.
///
/// # Errors
///
/// When a package is still installed or uninstalled against the instance.
pub(crate) fn verify(after: &Unsettled) -> Result<(), String> {
    after.leftover("winget", Package::id).map_or(Ok(()), Err)
}
