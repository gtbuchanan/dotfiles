//! Termux's font on disk: the link from `~/.termux/font.ttf` to the
//! instance's font, and the record kept in the font directory of the last
//! reload that made Termux read it.

use crate::error::Error;
use crate::termux::{self, State, Step};
use dotfiles_symlink::Found;
use std::fs;
use std::path::Path;

/// The file in the font directory that records the font Termux last
/// reloaded, and at which revision.
const RELOADED: &str = ".font.termux";

/// What Termux's `font_file` has of `font` in `dir` at `revision`. A link to
/// a font that isn't there counts as no link.
pub(crate) fn observe(
    font_file: &Path,
    dir: &Path,
    font: &str,
    revision: Option<&str>,
) -> Result<State, Error> {
    let found = dotfiles_symlink::find(font_file).map_err(Error::FontFileLink)?;
    let reloaded = fs::read_to_string(dir.join(RELOADED)).ok();
    let target = dir.join(font);
    Ok(State {
        linked: target.is_file() && found == Found::Symlink(target),
        reloaded: reloaded.as_deref() == Some(termux::reloaded(revision, font).as_str()),
    })
}

/// Links `font_file` to `font` in `dir`. The record of the last reload goes
/// first, so a reload that then fails is retried.
fn link(font_file: &Path, dir: &Path, font: &str) -> Result<(), Error> {
    let target = dir.join(font);
    if !target.is_file() {
        return Err(Error::NoFont {
            dir: dir.to_owned(),
            font: font.to_owned(),
        });
    }
    let _ = fs::remove_file(dir.join(RELOADED));
    dotfiles_symlink::create(font_file, &target).map_err(Error::FontFileLink)
}

/// Records that Termux reloaded `font` at `revision`.
fn record(dir: &Path, font: &str, revision: Option<&str>) -> Result<(), Error> {
    fs::write(dir.join(RELOADED), termux::reloaded(revision, font))
        .map_err(|source| Error::ReloadUnrecordable { source })
}

/// Takes the steps that bring `font_file` from `state` to using `font` in
/// `dir` at `revision`, with `reload` having Termux load its font again.
pub(crate) fn set(
    font_file: &Path,
    dir: &Path,
    font: &str,
    revision: Option<&str>,
    state: State,
    reload: impl Fn() -> Result<(), Error>,
) -> Result<(), Error> {
    for step in termux::steps(state) {
        match step {
            Step::Link => link(font_file, dir, font)?,
            Step::Reload => {
                reload()?;
                record(dir, font, revision)?;
            }
        }
    }
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use super::{link, observe};
    use crate::error::Error;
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
        assert!(matches!(
            link(&home.path().join("font.ttf"), &dir, "Mono.ttf"),
            Err(Error::NoFont { font, .. }) if font == "Mono.ttf"
        ));
    }
}
