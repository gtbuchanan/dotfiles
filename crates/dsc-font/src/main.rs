//! `dsc-font`: the `Dotfiles/Font` DSC resource, which makes the font files in
//! a directory available to the OS. On Windows it registers each with the
//! user; on Termux, given a `termuxFont`, it makes that font the terminal's.
//! Elsewhere the font system finds the directory itself, and the resource has
//! nothing to do. dsc runs it per instance as `get`, `test` or `set`, passing
//! the instance as JSON; see dsc-font.dsc.resource.json beside this crate's
//! manifest.

mod termux_font;
#[cfg(windows)]
mod windows;

use dotfiles_dsc_font::registry::Changes;
use dotfiles_dsc_font::termux::State;
use dotfiles_dsc_resource::Resource;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::ExitCode;

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Instance {
    path: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    revision: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    termux_font: Option<String>,
    /// Reported, never asked for, on Windows: whether every font in `path` is
    /// registered with the user, and no font gone from it still is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    registered: Option<bool>,
    /// Reported, never asked for, when the instance names a `termuxFont`:
    /// whether Termux's font file links to it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    termux_linked: Option<bool>,
    /// Reported, never asked for, when the instance names a `termuxFont`:
    /// whether Termux has reloaded it at `revision`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    termux_reloaded: Option<bool>,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    in_desired_state: Option<bool>,
}

/// What the instance has of its desired state now.
struct Observed {
    /// On Windows, what brings the registrations up to date.
    registry: Option<Changes>,
    /// With a `termuxFont`, what Termux has of it.
    termux: Option<State>,
}

impl Observed {
    fn settled(&self) -> bool {
        self.registry.as_ref().is_none_or(Changes::is_empty)
            && self.termux.is_none_or(State::settled)
    }
}

impl Instance {
    fn observe(&self) -> Result<Observed, String> {
        if let Some(font) = self.termux_font.as_deref() {
            if !cfg!(target_os = "android") {
                return Err("termuxFont applies on Termux only".to_owned());
            }
            dotfiles_dsc_font::termux::check(font)?;
        }
        #[cfg(windows)]
        let registry = Some(windows::changes(&self.path)?);
        #[cfg(not(windows))]
        let registry = None;
        let termux = self
            .termux_font
            .as_deref()
            .map(|font| {
                termux_font::observe(
                    &termux_font::font_file()?,
                    &self.path,
                    font,
                    self.revision.as_deref(),
                )
            })
            .transpose()?;
        Ok(Observed { registry, termux })
    }

    /// This instance as it stands, from what was `observed`.
    fn report(&self, observed: &Observed, in_desired_state: Option<bool>) -> Instance {
        Instance {
            path: self.path.clone(),
            revision: self.revision.clone(),
            termux_font: self.termux_font.clone(),
            registered: observed.registry.as_ref().map(Changes::is_empty),
            termux_linked: observed.termux.map(|state| state.linked),
            termux_reloaded: observed.termux.map(|state| state.reloaded),
            in_desired_state,
        }
    }
}

/// The resource: the fonts in a directory made available to the OS, as
/// `Instance` describes.
struct Font;

impl Resource for Font {
    type Instance = Instance;

    fn get(&self, instance: &Instance) -> Result<Instance, String> {
        Ok(instance.report(&instance.observe()?, None))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, String> {
        let observed = instance.observe()?;
        Ok(instance.report(&observed, Some(observed.settled())))
    }

    fn set(&self, instance: &Instance) -> Result<Instance, String> {
        let observed = instance.observe()?;
        #[cfg(windows)]
        if let Some(changes) = &observed.registry {
            windows::register(changes)?;
        }
        if let (Some(font), Some(state)) = (instance.termux_font.as_deref(), observed.termux) {
            termux_font::set(
                &termux_font::font_file()?,
                &instance.path,
                font,
                instance.revision.as_deref(),
                state,
            )?;
        }
        Ok(instance.report(&instance.observe()?, None))
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run("dsc-font", &Font)
}
