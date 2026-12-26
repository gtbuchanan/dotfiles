//! How far an installation is from what its instance asks.

use std::collections::BTreeSet;

/// The components of an instance that the installation doesn't hold as the
/// instance asks, by the instance's `_exist`.
pub type Unsettled = dotfiles_dsc_list::Unsettled<String>;

/// An instance asked for components where no installation matches; the
/// caller names the product and channel it looked for.
#[derive(Debug, PartialEq, Eq)]
pub struct NoInstallation;

/// How far `installed` is from `components` under `exist`, by
/// `dotfiles_dsc_list::unsettled`'s rules. `installed` holds the
/// installation's components lowercased, and is `None` where no installation
/// matches, which leaves nothing to remove.
///
/// # Errors
///
/// When `exist` asks for components and no installation matches.
pub fn unsettled(
    components: &[String],
    exist: bool,
    installed: Option<&BTreeSet<String>>,
) -> Result<Unsettled, NoInstallation> {
    if exist && installed.is_none() {
        return Err(NoInstallation);
    }
    Ok(dotfiles_dsc_list::unsettled(
        components,
        exist,
        String::as_str,
        |id| installed.is_some_and(|installed| installed.contains(&id.to_lowercase())),
    ))
}

#[cfg(test)]
mod tests {
    use super::{NoInstallation, Unsettled, unsettled};
    use std::collections::BTreeSet;

    fn ids(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|&id| id.to_owned()).collect()
    }

    fn set(ids: &[&str]) -> BTreeSet<String> {
        ids.iter().map(|&id| id.to_owned()).collect()
    }

    #[test]
    fn lists_a_component_that_is_not_installed() {
        assert_eq!(
            unsettled(&ids(&["A.B", "C.D"]), true, Some(&set(&["a.b"]))),
            Ok(Unsettled::Missing(ids(&["C.D"])))
        );
    }

    #[test]
    fn lists_no_component_installed_under_other_casing() {
        assert_eq!(
            unsettled(&ids(&["A.B"]), true, Some(&set(&["a.b"]))),
            Ok(Unsettled::Missing(Vec::new()))
        );
    }

    #[test]
    fn refuses_components_wanted_without_an_installation() {
        assert_eq!(unsettled(&ids(&["A.B"]), true, None), Err(NoInstallation));
    }

    #[test]
    fn lists_an_absent_component_that_is_installed() {
        assert_eq!(
            unsettled(&ids(&["A.B", "C.D"]), false, Some(&set(&["c.d"]))),
            Ok(Unsettled::Present(ids(&["C.D"])))
        );
    }

    #[test]
    fn lists_no_absent_component_without_an_installation() {
        assert_eq!(
            unsettled(&ids(&["A.B"]), false, None),
            Ok(Unsettled::Present(Vec::new()))
        );
    }
}
