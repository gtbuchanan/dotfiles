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

#[cfg(test)]
mod tests {
    use super::{observe, verify};
    use crate::Unsettled;
    use crate::fixtures::instance;
    use serde_json::json;

    #[test]
    fn observes_the_wanted_extensions_missing_from_the_listing() {
        let declared = instance(json!({"extensions": ["A.a", "b.b", "c.c"]}));
        assert_eq!(
            observe(&declared, Some("a.a\nc.c\n")),
            Ok(Unsettled::Missing(vec!["b.b".to_owned()]))
        );
    }

    #[test]
    fn observes_the_absent_extensions_in_the_listing() {
        let declared = instance(json!({"extensions": ["a.a", "b.b"], "_exist": false}));
        assert_eq!(
            observe(&declared, Some("B.b\n")),
            Ok(Unsettled::Present(vec!["b.b".to_owned()]))
        );
    }

    #[test]
    fn refuses_to_observe_wanted_extensions_without_vs_code() {
        let declared = instance(json!({"extensions": ["a.a"]}));
        assert_eq!(
            observe(&declared, None),
            Err("couldn't find code on PATH".to_owned())
        );
    }

    #[test]
    fn passes_a_settled_list() {
        assert_eq!(verify(&Unsettled::Missing(Vec::new())), Ok(()));
    }

    #[test]
    fn fails_a_list_code_left_unsettled() {
        assert_eq!(
            verify(&Unsettled::Missing(vec![
                "a.a".to_owned(),
                "b.b".to_owned()
            ])),
            Err("code left a.a b.b uninstalled".to_owned())
        );
    }
}
