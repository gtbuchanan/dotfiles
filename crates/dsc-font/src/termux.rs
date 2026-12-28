//! Termux's font: `~/.termux/font.ttf`, which links to a font, and the reload
//! that makes Termux read it.

use crate::error::Error;

/// One thing a set does for Termux.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Step {
    /// Point Termux's font file at the instance's font.
    Link,
    /// Have Termux load its font again.
    Reload,
}

/// What Termux has of the instance's font.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct State {
    /// Termux's font file links to the font.
    pub linked: bool,
    /// Termux has reloaded the font at its revision.
    pub reloaded: bool,
}

impl State {
    /// Whether Termux needs no step.
    #[must_use]
    pub fn settled(self) -> bool {
        self.linked && self.reloaded
    }
}

/// Rejects a `font` that names anything but a file directly in the font
/// directory.
///
/// # Errors
///
/// When `font` is empty, a dot entry, or holds a path separator.
pub fn check(font: &str) -> Result<(), Error> {
    if font.is_empty() || font == "." || font == ".." || font.contains(['/', '\\']) {
        return Err(Error::NotAFileName {
            font: font.to_owned(),
        });
    }
    Ok(())
}

/// What the reload record holds once Termux has reloaded `font` at
/// `revision`.
#[must_use]
pub fn reloaded(revision: Option<&str>, font: &str) -> String {
    format!("{} {font}\n", revision.unwrap_or_default())
}

/// The steps a set takes from `state`, in order.
#[must_use]
pub fn steps(state: State) -> Vec<Step> {
    if state.settled() {
        Vec::new()
    } else if state.linked {
        vec![Step::Reload]
    } else {
        vec![Step::Link, Step::Reload]
    }
}

#[cfg(test)]
mod tests {
    use super::{State, Step, check, reloaded, steps};
    use crate::error::Error;

    fn state(linked: bool, reloaded: bool) -> State {
        State { linked, reloaded }
    }

    #[test]
    fn takes_no_step_for_a_settled_font() {
        assert_eq!(steps(state(true, true)), []);
    }

    #[test]
    fn reloads_after_relinking_a_font_that_is_not_linked() {
        assert_eq!(steps(state(false, true)), [Step::Link, Step::Reload]);
    }

    #[test]
    fn reloads_a_font_not_reloaded_at_its_revision() {
        assert_eq!(steps(state(true, false)), [Step::Reload]);
    }

    #[test]
    fn records_the_revision_with_the_font() {
        assert_eq!(reloaded(Some("abc"), "Mono.ttf"), "abc Mono.ttf\n");
    }

    #[test]
    fn records_a_font_with_no_revision() {
        assert_eq!(reloaded(None, "Mono.ttf"), " Mono.ttf\n");
    }

    #[test]
    fn accepts_a_file_name() {
        assert!(matches!(check("Mono-Regular.ttf"), Ok(())));
    }

    #[test]
    fn rejects_a_font_in_another_directory() {
        assert!(matches!(
            check("../Mono.ttf"),
            Err(Error::NotAFileName { .. })
        ));
    }

    #[test]
    fn rejects_a_font_in_a_subdirectory() {
        assert!(matches!(
            check(r"sub\Mono.ttf"),
            Err(Error::NotAFileName { .. })
        ));
    }

    #[test]
    fn rejects_the_parent_directory() {
        assert!(matches!(check(".."), Err(Error::NotAFileName { .. })));
    }
}
