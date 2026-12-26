//! The `Dotfiles/ClaudeMcpServer` resource's decisions that `lib` doesn't
//! already hold.

use crate::{Desired, Server, settled};

/// Whether `set` left `name` as `desired` asks, from what Claude holds after.
///
/// # Errors
///
/// When it didn't.
pub(crate) fn verify(name: &str, desired: &Desired, after: Option<&Server>) -> Result<(), String> {
    if settled(desired, after) {
        Ok(())
    } else {
        Err(format!(
            "Claude doesn't hold {name} as declared after registering it"
        ))
    }
}
