//! What the resource decides about an instance, as pure functions of the
//! variable's entries: what to report, and what `set` writes.

use crate::instance::Instance;
use crate::{applied, in_desired_state, in_order, present};
use dotfiles_dsc_resource::{Exist, InDesiredState};

/// `instance` as `entries`, the variable's entries now, hold it, and whether
/// that is its desired state when known.
pub(crate) fn report(
    instance: &Instance,
    entries: &[String],
    expand: impl Fn(&str) -> String,
    in_desired_state: Option<bool>,
) -> Instance {
    Instance {
        scope: instance.scope,
        variable: instance.variable.clone(),
        entry: instance.entry.clone(),
        before: instance.before.clone(),
        exist: Exist(present(entries, &instance.entry, &expand)),
        in_order: Some(in_order(
            entries,
            &instance.entry,
            &instance.before,
            &expand,
        )),
        in_desired_state: in_desired_state.map(InDesiredState),
    }
}

/// The entries `set` writes in place of `entries`, or none when they already
/// satisfy `instance`.
pub(crate) fn rewrite(
    instance: &Instance,
    entries: &[String],
    expand: impl Fn(&str) -> String,
) -> Option<Vec<String>> {
    (!in_desired_state(entries, &instance.desired(), &expand))
        .then(|| applied(entries, &instance.desired(), &expand))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instance::fixtures::instance;
    use serde_json::json;

    fn entries(entries: &[&str]) -> Vec<String> {
        entries.iter().map(|&entry| entry.to_owned()).collect()
    }

    fn unexpanded(entry: &str) -> String {
        entry.to_owned()
    }

    #[test]
    fn reports_a_present_entry_existing() {
        let report = report(
            &instance(&json!({})),
            &entries(&[r"C:\wrappers"]),
            unexpanded,
            None,
        );
        assert!(report.exist.0);
    }

    #[test]
    fn reports_a_missing_entry_absent() {
        let report = report(
            &instance(&json!({})),
            &entries(&[r"C:\a"]),
            unexpanded,
            None,
        );
        assert!(!report.exist.0);
    }

    #[test]
    fn reports_an_entry_behind_its_anchor_out_of_order() {
        let instance = instance(&json!({"before": [r"C:\shims"]}));
        let entries = entries(&[r"C:\shims", r"C:\wrappers"]);
        assert_eq!(
            report(&instance, &entries, unexpanded, None).in_order,
            Some(false)
        );
    }

    #[test]
    fn writes_nothing_when_the_entries_satisfy_the_instance() {
        let entries = entries(&[r"C:\a", r"C:\wrappers"]);
        assert_eq!(rewrite(&instance(&json!({})), &entries, unexpanded), None);
    }

    #[test]
    fn writes_the_entries_with_a_missing_entry_added() {
        let entries = entries(&[r"C:\a"]);
        assert_eq!(
            rewrite(&instance(&json!({})), &entries, unexpanded),
            Some(vec![r"C:\a".to_owned(), r"C:\wrappers".to_owned()])
        );
    }

    #[test]
    fn compares_entries_expanded() {
        let instance = instance(&json!({"entry": r"%HOME%\wrappers"}));
        let entries = entries(&[r"C:\me\wrappers"]);
        let expand = |entry: &str| entry.replace("%HOME%", r"C:\me");
        assert_eq!(rewrite(&instance, &entries, expand), None);
    }
}
