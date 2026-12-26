//! How far a list is from what a system holds, for the DSC resources whose
//! instance keeps a list of items installed, or absent, by its `_exist`.

use std::collections::BTreeSet;

/// The items of a list that the system doesn't hold as the instance asks,
/// by the instance's `_exist`.
#[derive(Debug, PartialEq, Eq)]
pub enum Unsettled<T> {
    /// Kept installed: the items not installed now.
    Missing(Vec<T>),
    /// Kept uninstalled: the items installed now.
    Present(Vec<T>),
}

/// How far `items` are from `exist`, asking `installed` about each, each
/// item named once whatever the case of its `key`, in the list's order.
pub fn unsettled<T: Clone>(
    items: &[T],
    exist: bool,
    key: impl Fn(&T) -> &str,
    mut installed: impl FnMut(&T) -> bool,
) -> Unsettled<T> {
    match try_unsettled(items, exist, key, |item| {
        Ok::<_, std::convert::Infallible>(installed(item))
    }) {
        Ok(unsettled) => unsettled,
        Err(never) => match never {},
    }
}

/// `unsettled`, for an `installed` that can fail.
///
/// # Errors
///
/// When `installed` fails for an item.
pub fn try_unsettled<T: Clone, E>(
    items: &[T],
    exist: bool,
    key: impl Fn(&T) -> &str,
    mut installed: impl FnMut(&T) -> Result<bool, E>,
) -> Result<Unsettled<T>, E> {
    let mut seen = BTreeSet::new();
    let mut off = Vec::new();
    for item in items {
        if seen.insert(key(item).to_lowercase()) && installed(item)? != exist {
            off.push(item.clone());
        }
    }
    Ok(if exist {
        Unsettled::Missing(off)
    } else {
        Unsettled::Present(off)
    })
}

impl<T> Unsettled<T> {
    /// The items unsettled, missing or present by the variant.
    #[must_use]
    pub fn items(&self) -> &[T] {
        match self {
            Unsettled::Missing(items) | Unsettled::Present(items) => items,
        }
    }

    /// Whether the system holds the list as its instance asks.
    #[must_use]
    pub fn is_settled(&self) -> bool {
        self.items().is_empty()
    }

    /// The `_exist` to report: true unless the instance keeps its items
    /// uninstalled and none is installed.
    #[must_use]
    pub fn exist(&self) -> bool {
        match self {
            Unsettled::Missing(_) => true,
            Unsettled::Present(items) => !items.is_empty(),
        }
    }

    /// Where a `set` by `tool` left items unsettled, the error that names
    /// them by `key`.
    #[must_use]
    pub fn leftover(&self, tool: &str, key: impl Fn(&T) -> &str) -> Option<String> {
        let state = match self {
            Unsettled::Missing(_) => "uninstalled",
            Unsettled::Present(_) => "installed",
        };
        let names: Vec<&str> = self.items().iter().map(key).collect();
        (!self.is_settled()).then(|| format!("{tool} left {} {state}", names.join(" ")))
    }
}

#[cfg(test)]
mod tests {
    use super::{Unsettled, try_unsettled, unsettled};

    fn items(items: &[&str]) -> Vec<String> {
        items.iter().map(|&item| item.to_owned()).collect()
    }

    fn id(item: &String) -> &str {
        item
    }

    /// Whether `item` is among `installed`, whatever its case.
    fn among(installed: &[&str]) -> impl Fn(&String) -> bool {
        let installed: Vec<String> = installed.iter().map(|item| item.to_lowercase()).collect();
        move |item| installed.contains(&item.to_lowercase())
    }

    #[test]
    fn lists_the_items_not_installed_of_a_list_kept_installed() {
        assert_eq!(
            unsettled(&items(&["a", "b", "c"]), true, id, among(&["b"])),
            Unsettled::Missing(items(&["a", "c"]))
        );
    }

    #[test]
    fn lists_the_items_installed_of_a_list_kept_uninstalled() {
        assert_eq!(
            unsettled(&items(&["a", "b"]), false, id, among(&["b"])),
            Unsettled::Present(items(&["b"]))
        );
    }

    #[test]
    fn keeps_the_lists_order() {
        assert_eq!(
            unsettled(&items(&["b", "a"]), true, id, among(&[])),
            Unsettled::Missing(items(&["b", "a"]))
        );
    }

    #[test]
    fn names_an_item_listed_twice_in_different_case_once() {
        assert_eq!(
            unsettled(&items(&["A.b", "a.B"]), true, id, among(&[])),
            Unsettled::Missing(items(&["A.b"]))
        );
    }

    #[test]
    fn asks_about_an_item_listed_twice_once() {
        let mut asked = 0;
        let _ = unsettled(&items(&["A.b", "a.B"]), true, id, |_| {
            asked += 1;
            false
        });
        assert_eq!(asked, 1);
    }

    #[test]
    fn lists_an_item_installed_under_other_casing_as_present() {
        assert_eq!(
            unsettled(&items(&["A.B"]), false, id, among(&["a.b"])),
            Unsettled::Present(items(&["A.B"]))
        );
    }

    #[test]
    fn lists_what_a_fallible_check_finds() {
        assert_eq!(
            try_unsettled(&items(&["a", "b"]), true, id, |item| Ok::<_, ()>(
                item == "b"
            )),
            Ok(Unsettled::Missing(items(&["a"])))
        );
    }

    #[test]
    fn fails_when_the_check_fails_for_an_item() {
        assert_eq!(
            try_unsettled(&items(&["a"]), true, id, |_| Err("boom")),
            Err("boom")
        );
    }

    #[test]
    fn settles_when_nothing_is_missing() {
        assert!(Unsettled::<String>::Missing(Vec::new()).is_settled());
    }

    #[test]
    fn does_not_settle_while_an_item_is_present() {
        assert!(!Unsettled::Present(items(&["a"])).is_settled());
    }

    #[test]
    fn reports_a_list_kept_installed_as_existing() {
        assert!(Unsettled::Missing(items(&["a"])).exist());
    }

    #[test]
    fn reports_a_list_kept_uninstalled_as_existing_while_one_is_installed() {
        assert!(Unsettled::Present(items(&["a"])).exist());
    }

    #[test]
    fn reports_a_list_kept_uninstalled_as_gone_once_none_is_installed() {
        assert!(!Unsettled::<String>::Present(Vec::new()).exist());
    }

    #[test]
    fn names_the_items_a_set_left_uninstalled() {
        assert_eq!(
            Unsettled::Missing(items(&["a", "b"])).leftover("winget", id),
            Some("winget left a b uninstalled".to_owned())
        );
    }

    #[test]
    fn names_the_items_a_set_left_installed() {
        assert_eq!(
            Unsettled::Present(items(&["a"])).leftover("code", id),
            Some("code left a installed".to_owned())
        );
    }

    #[test]
    fn reports_nothing_left_once_settled() {
        assert_eq!(
            Unsettled::<String>::Missing(Vec::new()).leftover("winget", id),
            None
        );
    }
}
