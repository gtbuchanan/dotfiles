//! The `Dotfiles/WinGetPackage` resource's decisions that the rest of the
//! library doesn't already hold.

use crate::Unsettled;
use crate::error::Error;

/// Whether `set` left winget as its instance asks, from how far it is after.
///
/// # Errors
///
/// When a package is still installed or uninstalled against the instance.
pub(crate) fn verify(after: Unsettled) -> Result<(), Error> {
    if after.is_settled() {
        Ok(())
    } else {
        Err(Error::Unsettled(after))
    }
}

#[cfg(test)]
mod tests {
    use super::verify;
    use crate::error::Error;
    use crate::{Package, Unsettled};

    #[test]
    fn passes_a_settled_list() {
        assert!(verify(Unsettled::Present(Vec::new())).is_ok());
    }

    #[test]
    fn fails_a_list_winget_left_unsettled() {
        let left = Unsettled::Missing(vec![Package::Id("Git.Git".to_owned())]);
        assert!(matches!(
            verify(left),
            Err(Error::Unsettled(Unsettled::Missing(packages)))
                if packages == [Package::Id("Git.Git".to_owned())]
        ));
    }
}
