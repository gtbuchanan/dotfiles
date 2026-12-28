//! The `Dotfiles/MiseInstall` resource's decisions that `lib` doesn't already
//! hold.

use crate::error::Error;

/// Whether `mise install` left every pin installed, from what's `left`
/// missing after it.
///
/// # Errors
///
/// When a pin is still missing, as one `mise install` skips would be.
pub(crate) fn verify(left: &[String]) -> Result<(), Error> {
    if left.is_empty() {
        Ok(())
    } else {
        Err(Error::LeftMissing {
            tools: left.to_vec(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::verify;
    use crate::error::Error;

    #[test]
    fn passes_an_install_that_left_nothing_missing() {
        assert_eq!(verify(&[]).ok(), Some(()));
    }

    #[test]
    fn fails_an_install_that_left_pins_missing() {
        assert!(matches!(
            verify(&["fzf@0.76.0".to_owned(), "jq@1.8.2".to_owned()]),
            Err(Error::LeftMissing { tools }) if tools == ["fzf@0.76.0", "jq@1.8.2"]
        ));
    }
}
