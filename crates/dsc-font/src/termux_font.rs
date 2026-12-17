//! Termux's font on disk: `~/.termux/font.ttf`, the reload that makes Termux
//! read it, and the record of that reload kept in the font directory.

use dotfiles_dsc_font::termux::{self, State, Step};
use dotfiles_dsc_symlink::{Found, link};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The file in the font directory that records the font Termux last
/// reloaded, and at which revision.
const RELOADED: &str = ".font.termux";

/// Termux's font file, which links to the instance's font.
pub fn font_file() -> Result<PathBuf, String> {
    std::env::var_os("HOME")
        .map(|home| PathBuf::from(home).join(".termux/font.ttf"))
        .ok_or_else(|| "HOME is not set".to_owned())
}

/// What Termux's `font_file` has of `font` in `dir` at `revision`. A link to
/// a font that isn't there counts as no link.
pub fn observe(
    font_file: &Path,
    dir: &Path,
    font: &str,
    revision: Option<&str>,
) -> Result<State, String> {
    let found = link::find(font_file)?;
    let reloaded = fs::read_to_string(dir.join(RELOADED)).ok();
    let target = dir.join(font);
    Ok(State {
        linked: target.is_file() && found == Found::Symlink(target),
        reloaded: reloaded.as_deref() == Some(termux::reloaded(revision, font).as_str()),
    })
}

/// Links `font_file` to `font` in `dir`. The record of the last reload goes
/// first, so a reload that then fails is retried.
fn link(font_file: &Path, dir: &Path, font: &str) -> Result<(), String> {
    let target = dir.join(font);
    if !target.is_file() {
        return Err(format!("{} has no font {font}", dir.display()));
    }
    let _ = fs::remove_file(dir.join(RELOADED));
    link::create(font_file, &target)
}

/// Has Termux load its font again, then records which one it loaded.
fn reload(dir: &Path, font: &str, revision: Option<&str>) -> Result<(), String> {
    let status = Command::new("termux-reload-settings")
        .status()
        .map_err(|error| format!("couldn't run termux-reload-settings: {error}"))?;
    if !status.success() {
        return Err(format!("termux-reload-settings failed: {status}"));
    }
    fs::write(dir.join(RELOADED), termux::reloaded(revision, font))
        .map_err(|error| format!("couldn't record the reload: {error}"))
}

/// Takes the steps that bring `font_file` from `state` to using `font` in
/// `dir` at `revision`.
pub fn set(
    font_file: &Path,
    dir: &Path,
    font: &str,
    revision: Option<&str>,
    state: State,
) -> Result<(), String> {
    for step in termux::steps(state) {
        match step {
            Step::Link => link(font_file, dir, font)?,
            Step::Reload => reload(dir, font, revision)?,
        }
    }
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use super::{link, observe};
    use std::fs;

    #[test]
    fn reports_a_link_to_a_missing_font_as_unlinked() {
        let home = tempfile::tempdir().expect("a temporary directory");
        let dir = home.path().join("fonts");
        fs::create_dir(&dir).expect("the font directory");
        let font_file = home.path().join("font.ttf");
        std::os::unix::fs::symlink(dir.join("Mono.ttf"), &font_file).expect("a link");
        let state = observe(&font_file, &dir, "Mono.ttf", None).expect("observed");
        assert!(!state.linked);
    }

    #[test]
    fn refuses_to_link_a_font_missing_from_the_directory() {
        let home = tempfile::tempdir().expect("a temporary directory");
        let dir = home.path().join("fonts");
        fs::create_dir(&dir).expect("the font directory");
        assert!(link(&home.path().join("font.ttf"), &dir, "Mono.ttf").is_err());
    }
}
