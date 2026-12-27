//! `dsc-font`: the `Dotfiles/Font` DSC resource, which makes the font files in
//! a directory available to the OS. On Windows it registers each with the
//! user; on Termux, given a `termuxFont`, it makes that font the terminal's.
//! Elsewhere the font system finds the directory itself, and the resource has
//! nothing to do. dsc runs it per instance as `get`, `test` or `set`, passing
//! the instance as JSON; see dsc-font.dsc.resource.json beside this crate's
//! manifest.

#[cfg(windows)]
mod windows;

use dotfiles_dsc_font::effects::{Effects, Platform};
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
    fn changes(&self, dir: &Path) -> Result<Changes, String> {
        windows::changes(dir)
    }

    #[cfg(not(windows))]
    fn changes(&self, _dir: &Path) -> Result<Changes, String> {
        Err("only Windows registers fonts".to_owned())
    }

    #[cfg(windows)]
    fn register(&self, changes: &Changes) -> Result<(), String> {
        windows::register(changes)
    }

    #[cfg(not(windows))]
    fn register(&self, _changes: &Changes) -> Result<(), String> {
        Err("only Windows registers fonts".to_owned())
    }

    fn font_file(&self) -> Result<PathBuf, String> {
        std::env::var_os("HOME")
            .map(|home| PathBuf::from(home).join(".termux/font.ttf"))
            .ok_or_else(|| "HOME is not set".to_owned())
    }

    fn reload(&self) -> Result<(), String> {
        let status = Command::new("termux-reload-settings")
            .status()
            .map_err(|error| format!("couldn't run termux-reload-settings: {error}"))?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("termux-reload-settings failed: {status}"))
        }
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run("dsc-font", &Font::new(Live), String::clone)
}
