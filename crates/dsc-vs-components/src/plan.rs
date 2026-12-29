//! The `Dotfiles.Windows/VSComponents` resource's decisions that the rest of
//! the library doesn't already hold.

use crate::error::Error;
use crate::event::Event;
use crate::instance::Instance;
use crate::{Modified, NoInstallation, Unsettled, installation, installations, unsettled};

/// What `observe` found: the matching installation's directory, `None`
/// where none matches, and the components it doesn't hold as asked.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Observed {
    pub(crate) path: Option<String>,
    pub(crate) unsettled: Unsettled,
}

/// The installation's state against `instance`, from what vswhere printed.
///
/// # Errors
///
/// When vswhere's output can't be read, more than one installation matches,
/// or `instance` asks for components and none matches.
pub(crate) fn observe(instance: &Instance, printed: &str) -> Result<Observed, Error> {
    let all = installations(printed)?;
    let found = installation(&all, &instance.product_id, &instance.channel_id)?;
    Ok(Observed {
        path: found.map(|found| found.path.clone()),
        unsettled: unsettled(
            &instance.components,
            instance.exist.0,
            found.map(|found| &found.packages),
        )
        .map_err(|NoInstallation| Error::NotInstalled {
            product: instance.product_id.clone(),
            channel: instance.channel_id.clone(),
        })?,
    })
}

/// What `set` reports when the installer ended as `ended`, if anything.
pub(crate) fn notice(ended: &Modified) -> Option<Event> {
    (*ended == Modified::RebootRequired).then_some(Event::RebootRequired)
}

/// Whether `set` left the installation as its instance asks, from how far
/// it is after.
///
/// # Errors
///
/// When a component is still installed or uninstalled against the instance.
pub(crate) fn verify(after: Unsettled) -> Result<(), Error> {
    if after.is_settled() {
        Ok(())
    } else {
        Err(Error::Unsettled(after))
    }
}

#[cfg(test)]
mod tests {
    use super::{Observed, notice, observe, verify};
    use crate::error::Error;
    use crate::event::Event;
    use crate::fixtures::{CHANNEL, PATH, PRODUCT, VC, listing, nothing, wanting};
    use crate::{Modified, Unsettled};

    const EDITOR: &str = "Microsoft.VisualStudio.Workload.CoreEditor";

    fn ids(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|&id| id.to_owned()).collect()
    }

    #[test]
    fn observes_the_matching_installations_path() {
        let found = observe(&wanting(&[VC], true), &listing(&[VC])).expect("observed");
        assert_eq!(found.path.as_deref(), Some(PATH));
    }

    #[test]
    fn observes_a_wanted_component_the_installation_lacks_as_missing() {
        let found = observe(&wanting(&[VC, EDITOR], true), &listing(&[EDITOR]));
        assert_eq!(
            found.ok(),
            Some(Observed {
                path: Some(PATH.to_owned()),
                unsettled: Unsettled::Missing(ids(&[VC])),
            })
        );
    }

    #[test]
    fn observes_an_absent_component_the_installation_holds_as_present() {
        let found = observe(&wanting(&[VC], false), &listing(&[VC])).expect("observed");
        assert_eq!(found.unsettled, Unsettled::Present(ids(&[VC])));
    }

    #[test]
    fn observes_absent_components_without_an_installation_as_settled() {
        let found = observe(&wanting(&[VC], false), &nothing());
        assert_eq!(
            found.ok(),
            Some(Observed {
                path: None,
                unsettled: Unsettled::Present(Vec::new()),
            })
        );
    }

    #[test]
    fn names_the_product_and_channel_when_wanted_components_have_no_installation() {
        assert!(matches!(
            observe(&wanting(&[VC], true), &nothing()),
            Err(Error::NotInstalled { product, channel })
                if product == PRODUCT && channel == CHANNEL
        ));
    }

    #[test]
    fn fails_on_output_that_is_not_vswheres_json() {
        assert!(observe(&wanting(&[VC], false), "not json").is_err());
    }

    #[test]
    fn reports_a_restart_when_the_installer_needs_one() {
        assert_eq!(
            notice(&Modified::RebootRequired),
            Some(Event::RebootRequired)
        );
    }

    #[test]
    fn reports_nothing_when_the_installer_is_done() {
        assert_eq!(notice(&Modified::Done), None);
    }

    #[test]
    fn verifies_a_settled_installation() {
        assert!(verify(Unsettled::Missing(Vec::new())).is_ok());
    }

    #[test]
    fn names_a_component_the_installer_left_uninstalled() {
        assert!(matches!(
            verify(Unsettled::Missing(ids(&[VC]))),
            Err(Error::Unsettled(value)) if value == Unsettled::Missing(ids(&[VC]))
        ));
    }
}
