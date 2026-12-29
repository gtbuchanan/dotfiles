//! What the resource decides about an instance, as pure functions of the
//! platform and what it found: whether the instance applies there, whether
//! the fonts are in place, and what to report.

use crate::effects::Platform;
use crate::error::Error;
use crate::instance::Instance;
use crate::registry::Changes;
use crate::termux::{self, State};
use dotfiles_dsc_resource::InDesiredState;

/// What the instance has of its desired state now.
#[derive(Debug)]
pub(crate) struct Observed {
    /// On Windows, what brings the registrations up to date.
    pub(crate) registry: Option<Changes>,
    /// With a `termuxFont`, what Termux has of it.
    pub(crate) termux: Option<State>,
}

impl Observed {
    /// Whether the fonts are in place.
    pub(crate) fn settled(&self) -> bool {
        self.registry.as_ref().is_none_or(Changes::is_empty)
            && self.termux.is_none_or(State::settled)
    }
}

/// Rejects an instance that can't be applied on `platform`.
///
/// # Errors
///
/// When it names a `termuxFont` off Termux, or one that isn't a file name.
pub(crate) fn validate(instance: &Instance, platform: Platform) -> Result<(), Error> {
    let Some(font) = instance.termux_font.as_deref() else {
        return Ok(());
    };
    if platform != Platform::Termux {
        return Err(Error::TermuxFontOffTermux);
    }
    termux::check(font)
}

/// `instance` as it stands, from what was `observed`, and whether that is
/// its desired state when known.
pub(crate) fn report(
    instance: &Instance,
    observed: &Observed,
    in_desired_state: Option<bool>,
) -> Instance {
    Instance {
        path: instance.path.clone(),
        revision: instance.revision.clone(),
        termux_font: instance.termux_font.clone(),
        registered: observed.registry.as_ref().map(Changes::is_empty),
        termux_linked: observed.termux.map(|state| state.linked),
        termux_reloaded: observed.termux.map(|state| state.reloaded),
        in_desired_state: in_desired_state.map(InDesiredState),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instance::fixtures::instance;
    use crate::registry::Value;
    use std::path::Path;

    /// Changes that register one font.
    fn registering() -> Changes {
        Changes {
            write: vec![Value {
                name: "Mono (TrueType)".to_owned(),
                data: r"C:\fonts\Mono.ttf".to_owned(),
            }],
            ..Changes::default()
        }
    }

    fn termux(linked: bool, reloaded: bool) -> State {
        State { linked, reloaded }
    }

    #[test]
    fn accepts_an_instance_without_a_termux_font_anywhere() {
        let instance = instance(Path::new("fonts"), None);
        assert!(matches!(validate(&instance, Platform::Other), Ok(())));
    }

    #[test]
    fn refuses_a_termux_font_off_termux() {
        let instance = instance(Path::new("fonts"), Some("Mono.ttf"));
        assert!(matches!(
            validate(&instance, Platform::Windows),
            Err(Error::TermuxFontOffTermux)
        ));
    }

    #[test]
    fn accepts_a_termux_font_on_termux() {
        let instance = instance(Path::new("fonts"), Some("Mono.ttf"));
        assert!(matches!(validate(&instance, Platform::Termux), Ok(())));
    }

    #[test]
    fn refuses_a_termux_font_that_isn_t_a_file_name() {
        let instance = instance(Path::new("fonts"), Some("../Mono.ttf"));
        assert!(matches!(
            validate(&instance, Platform::Termux),
            Err(Error::NotAFileName { .. })
        ));
    }

    #[test]
    fn finds_fonts_awaiting_registration_unsettled() {
        let observed = Observed {
            registry: Some(registering()),
            termux: None,
        };
        assert!(!observed.settled());
    }

    #[test]
    fn finds_a_termux_font_awaiting_a_reload_unsettled() {
        let observed = Observed {
            registry: None,
            termux: Some(termux(true, false)),
        };
        assert!(!observed.settled());
    }

    #[test]
    fn finds_nothing_to_do_settled() {
        let observed = Observed {
            registry: Some(Changes::default()),
            termux: Some(termux(true, true)),
        };
        assert!(observed.settled());
    }

    #[test]
    fn reports_fonts_awaiting_registration_unregistered() {
        let observed = Observed {
            registry: Some(registering()),
            termux: None,
        };
        let report = report(&instance(Path::new("fonts"), None), &observed, None);
        assert_eq!(report.registered, Some(false));
    }

    #[test]
    fn reports_no_registration_where_nothing_registers() {
        let observed = Observed {
            registry: None,
            termux: None,
        };
        let report = report(&instance(Path::new("fonts"), None), &observed, None);
        assert_eq!(report.registered, None);
    }

    #[test]
    fn reports_whether_termux_links_and_reloaded_the_font() {
        let observed = Observed {
            registry: None,
            termux: Some(termux(true, false)),
        };
        let report = report(
            &instance(Path::new("fonts"), Some("Mono.ttf")),
            &observed,
            None,
        );
        assert_eq!(
            (report.termux_linked, report.termux_reloaded),
            (Some(true), Some(false))
        );
    }
}
