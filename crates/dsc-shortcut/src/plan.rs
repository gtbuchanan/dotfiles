//! What `set` does to bring a shortcut to its instance.

use crate::in_desired_state;
use crate::instance::Instance;

/// What `set` does to the link at an instance's path.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Step {
    /// Leave it: it's as the instance asks.
    Keep,
    /// Write it to the instance's target.
    Write,
    /// Remove it.
    Remove,
}

/// The step that brings the link, whose target is `actual` or which is
/// missing when that's none, to `instance`.
pub(crate) fn step(instance: &Instance, actual: Option<&str>) -> Step {
    if in_desired_state(instance.exist, actual, &instance.target) {
        Step::Keep
    } else if instance.exist {
        Step::Write
    } else {
        Step::Remove
    }
}
