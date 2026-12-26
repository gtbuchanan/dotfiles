//! What the resource decides about an instance, as pure functions of the
//! platform and what it found: whether the instance applies there, whether
//! the fonts are in place, and what to report.

use crate::effects::Platform;
use crate::instance::Instance;
use crate::registry::Changes;
use crate::termux::{self, State};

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
pub(crate) fn validate(instance: &Instance, platform: Platform) -> Result<(), String> {
    let Some(font) = instance.termux_font.as_deref() else {
        return Ok(());
    };
    if platform != Platform::Termux {
        return Err("termuxFont applies on Termux only".to_owned());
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
        in_desired_state,
    }
}
