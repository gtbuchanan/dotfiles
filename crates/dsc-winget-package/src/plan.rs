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

#[cfg(test)]
mod tests {
    use super::verify;
    use crate::{Package, Unsettled};

    #[test]
    fn passes_a_settled_list() {
        assert_eq!(verify(&Unsettled::Present(Vec::new())), Ok(()));
    }

    #[test]
    fn fails_a_list_winget_left_unsettled() {
        assert_eq!(
            verify(&Unsettled::Missing(vec![
                Package::Id("Git.Git".to_owned()),
                Package::Id("jqlang.jq".to_owned()),
            ])),
            Err("winget left Git.Git jqlang.jq uninstalled".to_owned())
        );
    }
}
