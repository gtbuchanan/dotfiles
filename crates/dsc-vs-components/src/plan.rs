//! The `Dotfiles.Windows/VSComponents` resource's decisions that the rest of
//! the library doesn't already hold.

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
pub(crate) fn observe(instance: &Instance, printed: &str) -> Result<Observed, String> {
    let all = installations(printed)?;
    let found = installation(&all, &instance.product_id, &instance.channel_id)?;
    Ok(Observed {
        path: found.map(|found| found.path.clone()),
        unsettled: unsettled(
            &instance.components,
            instance.exist,
            found.map(|found| &found.packages),
        )
        .map_err(|NoInstallation| {
            format!(
                "{} isn't installed from {}",
                instance.product_id, instance.channel_id
            )
        })?,
    })
}

/// The warning `set` gives when the installer ended as `ended`, if any.
pub(crate) fn notice(ended: &Modified) -> Option<&'static str> {
    (*ended == Modified::RebootRequired).then_some(
        "the Visual Studio installer changed the components; the change takes effect after a restart",
    )
}

/// Whether `set` left the installation as its instance asks, from how far
/// it is after.
///
/// # Errors
///
/// When a component is still installed or uninstalled against the instance.
pub(crate) fn verify(after: &Unsettled) -> Result<(), String> {
    after
        .leftover("the Visual Studio installer", String::as_str)
        .map_or(Ok(()), Err)
}
