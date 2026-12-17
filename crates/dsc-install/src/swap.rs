//! Moves an extracted build into its install directory a file at a time.
//! Windows won't overwrite or delete an executable that is running, or a
//! library one has loaded, but will rename either, so each file the new build
//! replaces is first renamed aside with an `.old` suffix. Whatever of those
//! can't be deleted yet is swept up by a later install.

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

const ASIDE: &str = "old";

/// How many copies of one file can be set aside at once: one per update made
/// while an older copy is still running.
const ASIDE_LIMIT: u32 = 100;

/// What `target`'s `stamp` file records about the build installed in it, if
/// one is.
#[must_use]
pub fn installed(target: &Path, stamp: &str) -> Option<String> {
    fs::read_to_string(target.join(stamp))
        .ok()
        .map(|record| record.trim().to_owned())
        .filter(|record| !record.is_empty())
}

/// Moves the build extracted into `staging` into `target`, removes what the
/// previous install placed that this one lacks, and stores `record` about it
/// in the file `stamp`. Files the program writes into `target` itself, such as
/// runtime state, are left alone. The record goes last, so an install that
/// fails partway is retried by the next set.
///
/// # Errors
///
/// When a file can't be moved or the record can't be stored.
pub fn install(staging: &Path, target: &Path, stamp: &str, record: &str) -> io::Result<()> {
    let staged = files(staging)?;
    let placed = placed(target, stamp);
    fs::create_dir_all(target)?;
    for relative in &staged {
        let destination = target.join(relative);
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)?;
        }
        if destination.exists() {
            set_aside(&destination)?;
        }
        fs::rename(staging.join(relative), &destination)?;
    }
    let previous = match placed {
        Some(placed) => placed,
        None if target.join(stamp).exists() => files(target)?
            .into_iter()
            .filter(|relative| !is_kept(relative, stamp))
            .collect(),
        None => BTreeSet::new(),
    };
    for relative in previous.difference(&staged) {
        let path = target.join(relative);
        if path.exists() {
            set_aside(&path)?;
        }
    }
    fs::write(target.join(list(stamp)), render_list(&staged))?;
    fs::write(target.join(stamp), record)?;
    sweep(target)
}

/// The file beside `stamp` that lists the files the install placed.
fn list(stamp: &str) -> String {
    format!("{stamp}.files")
}

/// The files the last install into `target` placed, or none when it kept no
/// list. An install made before the list was kept has a record and no list,
/// and `install` removes every file but the record from it once; a directory
/// with neither came from outside the resource, so `install` removes nothing
/// from it.
fn placed(target: &Path, stamp: &str) -> Option<BTreeSet<PathBuf>> {
    fs::read_to_string(target.join(list(stamp)))
        .ok()
        .map(|text| {
            text.lines()
                .filter(|line| !line.is_empty())
                .map(PathBuf::from)
                .collect()
        })
}

/// `files` as the list stores them, a path per line with `/` between its
/// components on every OS.
fn render_list(files: &BTreeSet<PathBuf>) -> String {
    files
        .iter()
        .map(|relative| {
            let components: Vec<_> = relative
                .components()
                .map(|component| component.as_os_str().to_string_lossy())
                .collect();
            components.join("/") + "\n"
        })
        .collect()
}

/// Deletes what earlier installs set aside, leaving any file still in use.
fn sweep(target: &Path) -> io::Result<()> {
    for relative in files(target)? {
        if is_aside(&relative) {
            let _ = fs::remove_file(target.join(relative));
        }
    }
    Ok(())
}

/// Renames `path` out of the way, then deletes it if nothing holds it open.
fn set_aside(path: &Path) -> io::Result<()> {
    let aside = (0..ASIDE_LIMIT)
        .map(|n| aside_name(path, n))
        .find(|candidate| !candidate.exists() || fs::remove_file(candidate).is_ok())
        .ok_or_else(|| {
            io::Error::other(format!(
                "{} has {ASIDE_LIMIT} copies set aside and still in use",
                path.display()
            ))
        })?;
    fs::rename(path, &aside)?;
    let _ = fs::remove_file(&aside);
    Ok(())
}

fn aside_name(path: &Path, n: u32) -> PathBuf {
    let mut name = OsString::from(path.as_os_str());
    if n > 0 {
        name.push(format!(".{n}"));
    }
    name.push(format!(".{ASIDE}"));
    PathBuf::from(name)
}

fn is_aside(relative: &Path) -> bool {
    relative
        .extension()
        .is_some_and(|extension| extension == ASIDE)
}

/// What an install with no list of its own files leaves alone among those a
/// new build lacks: its record and list, and files set aside that are still
/// in use.
fn is_kept(relative: &Path, stamp: &str) -> bool {
    relative == Path::new(stamp) || relative == Path::new(&list(stamp)) || is_aside(relative)
}

/// Every file under `root`, relative to it.
fn files(root: &Path) -> io::Result<BTreeSet<PathBuf>> {
    if !root.exists() {
        return Ok(BTreeSet::new());
    }
    WalkDir::new(root)
        .into_iter()
        .filter(|entry| {
            entry
                .as_ref()
                .map_or(true, |entry| !entry.file_type().is_dir())
        })
        .map(|entry| {
            let entry = entry.map_err(io::Error::from)?;
            Ok(entry
                .path()
                .strip_prefix(root)
                .expect("walkdir yields paths under its root")
                .to_path_buf())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    const STAMP: &str = ".stamp";

    struct Fixture {
        _root: TempDir,
        staging: std::path::PathBuf,
        target: std::path::PathBuf,
    }

    fn fixture() -> Fixture {
        let root = tempfile::tempdir().unwrap();
        let staging = root.path().join("staging");
        let target = root.path().join("target");
        fs::create_dir_all(&staging).unwrap();
        Fixture {
            _root: root,
            staging,
            target,
        }
    }

    fn write(path: &Path, contents: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }

    fn read(path: &Path) -> String {
        fs::read_to_string(path).unwrap()
    }

    #[test]
    fn installs_nested_files_into_an_empty_directory() {
        let f = fixture();
        write(&f.staging.join("mesa/opengl32.dll"), "gl");
        install(&f.staging, &f.target, STAMP, "aa").unwrap();
        assert_eq!(read(&f.target.join("mesa/opengl32.dll")), "gl");
    }

    #[test]
    fn replaces_a_file_the_new_build_changed() {
        let f = fixture();
        write(&f.target.join("wezterm.exe"), "old");
        write(&f.staging.join("wezterm.exe"), "new");
        install(&f.staging, &f.target, STAMP, "aa").unwrap();
        assert_eq!(read(&f.target.join("wezterm.exe")), "new");
    }

    #[test]
    fn removes_a_file_the_new_build_dropped_from_a_recorded_install_with_no_list() {
        let f = fixture();
        write(&f.target.join(STAMP), "legacy");
        write(&f.target.join("dropped.dll"), "old");
        write(&f.staging.join("wezterm.exe"), "new");
        install(&f.staging, &f.target, STAMP, "aa").unwrap();
        assert!(!f.target.join("dropped.dll").exists());
    }

    #[test]
    fn sweeps_a_file_set_aside_earlier() {
        let f = fixture();
        write(&f.target.join("wezterm-gui.exe.old"), "older");
        write(&f.staging.join("wezterm-gui.exe"), "new");
        install(&f.staging, &f.target, STAMP, "aa").unwrap();
        assert!(!f.target.join("wezterm-gui.exe.old").exists());
    }

    #[test]
    fn keeps_the_files_of_a_directory_no_install_recorded() {
        let f = fixture();
        write(&f.target.join("run/12716.load"), "state");
        write(&f.staging.join("ble.sh"), "v1");
        install(&f.staging, &f.target, STAMP, "aa").unwrap();
        assert_eq!(
            fs::read_to_string(f.target.join("run/12716.load")).ok(),
            Some("state".to_owned())
        );
    }

    #[test]
    fn keeps_a_file_the_install_did_not_place() {
        let f = fixture();
        write(&f.staging.join("ble.sh"), "v1");
        install(&f.staging, &f.target, STAMP, "aa").unwrap();
        write(&f.target.join("run/12716.load"), "state");
        write(&f.staging.join("ble.sh"), "v2");
        install(&f.staging, &f.target, STAMP, "bb").unwrap();
        assert_eq!(
            fs::read_to_string(f.target.join("run/12716.load")).ok(),
            Some("state".to_owned())
        );
    }

    #[test]
    fn removes_a_placed_file_the_new_build_dropped() {
        let f = fixture();
        write(&f.staging.join("lib/old.sh"), "v1");
        install(&f.staging, &f.target, STAMP, "aa").unwrap();
        write(&f.staging.join("ble.sh"), "v2");
        install(&f.staging, &f.target, STAMP, "bb").unwrap();
        assert!(!f.target.join("lib/old.sh").exists());
    }

    #[test]
    fn removes_a_file_an_update_placed_that_the_next_drops() {
        let f = fixture();
        write(&f.staging.join("ble.sh"), "v1");
        install(&f.staging, &f.target, STAMP, "aa").unwrap();
        write(&f.staging.join("ble.sh"), "v2");
        write(&f.staging.join("lib/new.sh"), "v2");
        install(&f.staging, &f.target, STAMP, "bb").unwrap();
        write(&f.staging.join("ble.sh"), "v3");
        install(&f.staging, &f.target, STAMP, "cc").unwrap();
        assert!(!f.target.join("lib/new.sh").exists());
    }

    #[test]
    fn records_the_installed_digest() {
        let f = fixture();
        write(&f.staging.join("wezterm.exe"), "new");
        install(&f.staging, &f.target, STAMP, "aa").unwrap();
        assert_eq!(installed(&f.target, STAMP).as_deref(), Some("aa"));
    }

    /// A copy of `PING.EXE` stands in for a running `WezTerm`: it runs for
    /// as long as it pings, with no console to need.
    #[cfg(windows)]
    #[test]
    fn replaces_an_executable_that_is_running() {
        let f = fixture();
        let running = f.target.join("wezterm-gui.exe");
        fs::create_dir_all(&f.target).unwrap();
        let system = std::env::var_os("SystemRoot").unwrap();
        fs::copy(Path::new(&system).join(r"System32\PING.EXE"), &running).unwrap();
        let mut child = std::process::Command::new(&running)
            .args(["-n", "30", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        write(&f.staging.join("wezterm-gui.exe"), "new");
        let installed = install(&f.staging, &f.target, STAMP, "aa");
        let _ = child.kill();
        let _ = child.wait();
        installed.unwrap();
        assert_eq!(read(&running), "new");
    }

    #[test]
    fn reports_nothing_installed_without_a_record() {
        let f = fixture();
        write(&f.target.join("wezterm.exe"), "unrecorded");
        assert_eq!(installed(&f.target, STAMP), None);
    }
}
