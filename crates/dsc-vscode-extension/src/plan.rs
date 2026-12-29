//! The `Dotfiles/VSCodeExtension` resource's decisions that `lib` doesn't
//! already hold.

use crate::error::Error;
use crate::instance::Instance;
use crate::{Unsettled, installed, unsettled};

/// How far VS Code is from `instance`, from what `code --list-extensions`
/// printed, or `None` where VS Code isn't on PATH.
///
/// # Errors
///
/// When `instance` asks for extensions and VS Code isn't on PATH.
pub(crate) fn observe(instance: &Instance, listing: Option<&str>) -> Result<Unsettled, Error> {
    let listed = listing.map(installed);
    unsettled(&instance.extensions, instance.exist.0, listed.as_ref())
}

/// Whether `set` left VS Code as its instance asks, from how far it is after.
///
/// # Errors
///
/// When an extension is still installed or uninstalled against the instance.
pub(crate) fn verify(after: Unsettled) -> Result<(), Error> {
    if after.is_settled() {
        Ok(())
    } else {
        Err(Error::Unsettled(after))
    }
}

#[cfg(test)]
mod tests {
    use super::{observe, verify};
    use crate::Unsettled;
    use crate::error::Error;
    use crate::fixtures::instance;
    use serde_json::json;

    #[test]
    fn observes_the_wanted_extensions_missing_from_the_listing() {
        let declared = instance(json!({"extensions": ["A.a", "b.b", "c.c"]}));
        assert_eq!(
            observe(&declared, Some("a.a\nc.c\n")).ok(),
            Some(Unsettled::Missing(vec!["b.b".to_owned()]))
        );
    }

    #[test]
    fn observes_the_absent_extensions_in_the_listing() {
        let declared = instance(json!({"extensions": ["a.a", "b.b"], "_exist": false}));
        assert_eq!(
            observe(&declared, Some("B.b\n")).ok(),
            Some(Unsettled::Present(vec!["b.b".to_owned()]))
        );
    }

    #[test]
    fn refuses_to_observe_wanted_extensions_without_vs_code() {
        let declared = instance(json!({"extensions": ["a.a"]}));
        assert!(matches!(observe(&declared, None), Err(Error::NoCode)));
    }

    #[test]
    fn passes_a_settled_list() {
        assert!(verify(Unsettled::Missing(Vec::new())).is_ok());
    }

    #[test]
    fn fails_a_list_code_left_unsettled() {
        let left = || Unsettled::Missing(vec!["a.a".to_owned()]);
        assert!(matches!(
            verify(left()),
            Err(Error::Unsettled(unsettled)) if unsettled == left()
        ));
    }
}
