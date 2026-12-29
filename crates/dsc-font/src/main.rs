//! `dsc-font`: the `Dotfiles/Font` DSC resource, which makes the font files in
//! a directory available to the OS. On Windows it registers each with the
//! user; on Termux, given a `termuxFont`, it makes that font the terminal's.
//! Elsewhere the font system finds the directory itself, and the resource has
//! nothing to do. dsc runs it per instance as `get`, `test` or `set`, passing
//! the instance as JSON. `dsc-font manifest` prints the resource manifest dsc
//! discovers it by.

#[cfg(windows)]
mod windows;

use dotfiles_dsc_font::effects::{Effects, Platform};
use dotfiles_dsc_font::error::Error;
use dotfiles_dsc_font::registry::Changes;
use dotfiles_dsc_font::resource::Font;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

/// The resource's effects as the binary has them: the OS it was built for,
/// the registry on Windows, and Termux's home and reload command.
struct Live;

impl Effects for Live {
    fn platform(&self) -> Platform {
        if cfg!(windows) {
            Platform::Windows
        } else if cfg!(target_os = "android") {
            Platform::Termux
        } else {
            Platform::Other
        }
    }

    #[cfg(windows)]
    fn changes(&self, dir: &Path) -> Result<Changes, Error> {
        windows::changes(dir)
    }

    #[cfg(not(windows))]
    fn changes(&self, _dir: &Path) -> Result<Changes, Error> {
        Err(Error::RegistrationOffWindows)
    }

    #[cfg(windows)]
    fn register(&self, changes: &Changes) -> Result<(), Error> {
        windows::register(changes)
    }

    #[cfg(not(windows))]
    fn register(&self, _changes: &Changes) -> Result<(), Error> {
        Err(Error::RegistrationOffWindows)
    }

    fn font_file(&self) -> Result<PathBuf, Error> {
        std::env::var_os("HOME")
            .map(|home| PathBuf::from(home).join(".termux/font.ttf"))
            .ok_or(Error::NoHome)
    }

    fn reload(&self) -> Result<(), Error> {
        let status = Command::new("termux-reload-settings")
            .status()
            .map_err(|source| Error::ReloadUnrunnable { source })?;
        if status.success() {
            Ok(())
        } else {
            Err(Error::ReloadFailed { status })
        }
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run_with_manifest(
        "dsc-font",
        env!("CARGO_PKG_VERSION"),
        &Font::new(Live),
        dotfiles_dsc_resource::render_chain,
    )
}
