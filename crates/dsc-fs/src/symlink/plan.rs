//! What `set` does to bring a link to its instance.

use crate::symlink::Found;
use crate::symlink::in_desired_state;
use crate::symlink::instance::Instance;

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
    if in_desired_state(instance.exist.0, found, &instance.target) {
        Step::Keep
    } else if instance.exist.0 {
        Step::Create
    } else {
        Step::Remove
    }
}

#[cfg(test)]
mod tests {
    use super::{Step, step};
    use crate::symlink::Found;
    use crate::symlink::fixtures::{TARGET, instance};
    use std::path::PathBuf;

    #[test]
    fn keeps_a_link_to_the_target() {
        assert_eq!(
            step(&instance(true), &Found::Symlink(PathBuf::from(TARGET))),
            Step::Keep
        );
    }

    #[test]
    fn creates_a_missing_link() {
        assert_eq!(step(&instance(true), &Found::Missing), Step::Create);
    }

    #[test]
    fn creates_a_link_over_a_file_in_the_way() {
        assert_eq!(step(&instance(true), &Found::Other), Step::Create);
    }

    #[test]
    fn removes_a_link_none_is_wanted_at() {
        assert_eq!(
            step(&instance(false), &Found::Symlink(PathBuf::from(TARGET))),
            Step::Remove
        );
    }

    #[test]
    fn keeps_a_file_that_is_no_link_when_none_is_wanted() {
        assert_eq!(step(&instance(false), &Found::Other), Step::Keep);
    }
}
