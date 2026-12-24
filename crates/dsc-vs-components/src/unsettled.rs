//! How far an installation is from what its instance asks.

use std::collections::BTreeSet;

/// The components of an instance that the installation doesn't hold as the
/// instance asks, by the instance's `_exist`.
#[derive(Debug, PartialEq, Eq)]
pub enum Unsettled {
    /// Kept installed: the components not installed now.
    Missing(Vec<String>),
    /// Kept uninstalled: the components installed now.
    Present(Vec<String>),
}

/// An instance asked for components where no installation matches; the
/// caller names the product and channel it looked for.
#[derive(Debug, PartialEq, Eq)]
pub struct NoInstallation;

/// How far `installed` is from `components` under `exist`, each component
/// named once, in the list's order. `installed` is `None` where no
/// installation matches, which leaves nothing to remove.
///
/// # Errors
///
/// When `exist` asks for components and no installation matches.
pub fn unsettled(
    components: &[String],
    exist: bool,
    installed: Option<&BTreeSet<String>>,
) -> Result<Unsettled, NoInstallation> {
    let none = BTreeSet::new();
    let installed = match (installed, exist) {
        (Some(installed), _) => installed,
        (None, false) => &none,
        (None, true) => return Err(NoInstallation),
    };
    let mut seen = BTreeSet::new();
    let off: Vec<String> = components
        .iter()
        .filter(|id| {
            let id = id.to_lowercase();
            installed.contains(&id) != exist && seen.insert(id)
        })
        .cloned()
        .collect();
    Ok(if exist {
        Unsettled::Missing(off)
    } else {
        Unsettled::Present(off)
    })
}

impl Unsettled {
    /// The components named, missing or present by the variant.
    #[must_use]
    pub fn ids(&self) -> &[String] {
        match self {
            Unsettled::Missing(ids) | Unsettled::Present(ids) => ids,
        }
    }

    /// Whether the installation holds the instance as it asks.
    #[must_use]
    pub fn is_settled(&self) -> bool {
        self.ids().is_empty()
    }

    /// The `_exist` to report: true unless the instance keeps its
    /// components uninstalled and none is installed.
    #[must_use]
    pub fn exist(&self) -> bool {
        match self {
            Unsettled::Missing(_) => true,
            Unsettled::Present(ids) => !ids.is_empty(),
        }
    }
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
    fn lists_a_component_repeated_under_other_casing_once() {
        assert_eq!(
            unsettled(&ids(&["A.b", "a.B"]), true, Some(&BTreeSet::new())),
            Ok(Unsettled::Missing(ids(&["A.b"])))
        );
    }

    #[test]
    fn keeps_the_wanted_order() {
        assert_eq!(
            unsettled(&ids(&["b", "a"]), true, Some(&BTreeSet::new())),
            Ok(Unsettled::Missing(ids(&["b", "a"])))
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

    #[test]
    fn settles_when_nothing_is_missing() {
        assert!(Unsettled::Missing(Vec::new()).is_settled());
    }

    #[test]
    fn does_not_settle_while_a_component_is_present() {
        assert!(!Unsettled::Present(ids(&["A.B"])).is_settled());
    }

    #[test]
    fn reports_kept_components_as_existing() {
        assert!(Unsettled::Missing(ids(&["A.B"])).exist());
    }

    #[test]
    fn reports_absent_components_as_existing_while_one_is_installed() {
        assert!(Unsettled::Present(ids(&["A.B"])).exist());
    }

    #[test]
    fn reports_absent_components_as_gone_once_none_is_installed() {
        assert!(!Unsettled::Present(Vec::new()).exist());
    }
}
