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

#[cfg(test)]
mod tests {
    use super::verify;

    #[test]
    fn passes_an_install_that_left_nothing_missing() {
        assert_eq!(verify(&[]), Ok(()));
    }

    #[test]
    fn fails_an_install_that_left_pins_missing() {
        assert_eq!(
            verify(&["fzf@0.76.0".to_owned(), "jq@1.8.2".to_owned()]),
            Err("mise install left fzf@0.76.0, jq@1.8.2 missing".to_owned())
        );
    }
}
