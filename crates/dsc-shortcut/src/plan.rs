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
    if in_desired_state(instance.exist.0, actual, &instance.target) {
        Step::Keep
    } else if instance.exist.0 {
        Step::Write
    } else {
        Step::Remove
    }
}

#[cfg(test)]
mod tests {
    use super::{Step, step};
    use crate::fixtures::{TARGET, instance};

    #[test]
    fn keeps_a_link_to_the_target() {
        assert_eq!(step(&instance(true), Some(TARGET)), Step::Keep);
    }

    #[test]
    fn writes_a_missing_link() {
        assert_eq!(step(&instance(true), None), Step::Write);
    }

    #[test]
    fn writes_a_link_to_another_target() {
        assert_eq!(step(&instance(true), Some(r"C:\Old.exe")), Step::Write);
    }

    #[test]
    fn removes_a_link_none_is_wanted_at() {
        assert_eq!(step(&instance(false), Some(TARGET)), Step::Remove);
    }

    #[test]
    fn keeps_a_missing_link_none_is_wanted_at() {
        assert_eq!(step(&instance(false), None), Step::Keep);
    }
}
