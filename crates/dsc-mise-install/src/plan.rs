//! The `Dotfiles/MiseInstall` resource's decisions that `lib` doesn't already
//! hold.

/// Whether `mise install` left every pin installed, from what's `left`
/// missing after it.
///
/// # Errors
///
/// When a pin is still missing, as one `mise install` skips would be.
pub(crate) fn verify(left: &[String]) -> Result<(), String> {
    if left.is_empty() {
        Ok(())
    } else {
        Err(format!("mise install left {} missing", left.join(", ")))
    }
}
