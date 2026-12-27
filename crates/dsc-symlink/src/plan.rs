//! What `set` does to bring a link to its instance.

use crate::instance::Instance;
use crate::{Found, in_desired_state};

/// What `set` does at an instance's path.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Step {
    /// Leave it: it's as the instance asks.
    Keep,
    /// Link it to the instance's target.
    Create,
    /// Remove the link there.
    Remove,
}

/// The step that brings what was `found` at `instance`'s path to it.
pub(crate) fn step(instance: &Instance, found: &Found) -> Step {
    if in_desired_state(instance.exist, found, &instance.target) {
        Step::Keep
    } else if instance.exist {
        Step::Create
    } else {
        Step::Remove
    }
}
