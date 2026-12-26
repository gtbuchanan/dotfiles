//! The `Dotfiles/VSCodeExtension` resource's decisions that `lib` doesn't
//! already hold.

use crate::instance::Instance;
use crate::{Unsettled, installed, unsettled};

/// How far VS Code is from `instance`, from what `code --list-extensions`
/// printed, or `None` where VS Code isn't on PATH.
///
/// # Errors
///
/// When `instance` asks for extensions and VS Code isn't on PATH.
pub(crate) fn observe(instance: &Instance, listing: Option<&str>) -> Result<Unsettled, String> {
    let listed = listing.map(installed);
    unsettled(&instance.extensions, instance.exist, listed.as_ref())
}

/// Whether `set` left VS Code as its instance asks, from how far it is after.
///
/// # Errors
///
/// When an extension is still installed or uninstalled against the instance.
pub(crate) fn verify(after: &Unsettled) -> Result<(), String> {
    after.leftover("code", String::as_str).map_or(Ok(()), Err)
}
