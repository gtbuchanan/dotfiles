//! What the resource decides about an instance, as pure functions of the
//! variable's entries: what to report, and what `set` writes.

use crate::instance::Instance;
use crate::{applied, in_desired_state, in_order, present};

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
        exist: present(entries, &instance.entry, &expand),
        in_order: Some(in_order(
            entries,
            &instance.entry,
            &instance.before,
            &expand,
        )),
        in_desired_state,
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
