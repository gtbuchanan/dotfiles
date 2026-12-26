//! Finds a program a binary runs: on PATH, and on Windows, failing that, on
//! the PATH the registry holds, which a program installed since the process
//! started reaches before the process's own PATH does.

use std::path::PathBuf;

/// `program` as PATH resolves it, or on Windows, as the registry's machine
/// and user PATH resolve it; `None` where neither holds it.
///
/// dsc hands every resource the PATH it started with, so a program a
/// resource earlier in the same run installed sits only in the registry.
#[must_use]
pub fn find(program: &str) -> Option<PathBuf> {
    find_with(program, registry_path)
}

/// `program` as PATH resolves it, or, failing that, as the directories
/// `gained` returns resolve it; `None` where neither holds it. `gained`
/// runs only when PATH misses.
pub fn find_with(program: &str, gained: impl FnOnce() -> Vec<PathBuf>) -> Option<PathBuf> {
    which::which(program).ok().or_else(|| {
        let paths = std::env::join_paths(gained()).ok()?;
        let cwd = std::env::current_dir().ok()?;
        which::which_in(program, Some(paths), cwd).ok()
    })
}

/// The machine PATH then the user PATH, expanded, as Windows builds a new
/// process's PATH. An unreadable variable contributes nothing.
#[cfg(windows)]
fn registry_path() -> Vec<PathBuf> {
    use dotfiles_win_env::{Scope, expand, read};

    [Scope::AllUsers, Scope::CurrentUser]
        .into_iter()
        .flat_map(|scope| read(scope, "Path").unwrap_or_default())
        .map(|entry| PathBuf::from(expand(&entry)))
        .collect()
}

/// Nothing: only Windows keeps a PATH in a registry.
#[cfg(not(windows))]
fn registry_path() -> Vec<PathBuf> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::find_with;
    use std::fs;
    use std::path::{Path, PathBuf};

    /// A name no PATH holds, so only the gained directories can serve it.
    const PROGRAM: &str = "dotfiles-find-program-test";

    /// Writes an executable `PROGRAM` into `dir`, with the suffix and mode
    /// each OS needs for `which` to take it.
    fn executable(dir: &Path) -> PathBuf {
        let path = dir.join(format!("{PROGRAM}{}", std::env::consts::EXE_SUFFIX));
        fs::write(&path, "").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }
        path
    }

    #[test]
    fn finds_a_program_only_a_gained_directory_holds() {
        let dir = tempfile::tempdir().unwrap();
        let expected = executable(dir.path());

        let found = find_with(PROGRAM, || vec![dir.path().to_path_buf()]);

        assert_eq!(
            found.map(|path| fs::canonicalize(path).unwrap()),
            Some(fs::canonicalize(expected).unwrap())
        );
    }

    #[test]
    fn finds_nothing_where_no_directory_holds_the_program() {
        let dir = tempfile::tempdir().unwrap();

        assert_eq!(find_with(PROGRAM, || vec![dir.path().to_path_buf()]), None);
    }

    /* The registry read costs a process start nothing when PATH already
     * serves, which is every run but the first. */
    #[test]
    fn reads_no_gained_directories_when_path_holds_the_program() {
        let mut asked = false;

        let _ = find_with("cargo", || {
            asked = true;
            Vec::new()
        });

        assert!(!asked);
    }

    /* Windows stores its own directory in the machine PATH as
     * %SystemRoot%\system32, so it shows both that the registry was read and
     * that the entry was expanded. */
    #[cfg(windows)]
    #[test]
    fn reads_the_machine_path_from_the_registry() {
        let system = PathBuf::from(std::env::var("SystemRoot").unwrap()).join("System32");

        let dirs = super::registry_path();

        assert!(
            dirs.iter()
                .any(|dir| dir.as_os_str().eq_ignore_ascii_case(system.as_os_str())),
            "{dirs:?}"
        );
    }

    #[cfg(windows)]
    #[test]
    fn leaves_no_registry_path_entry_unexpanded() {
        let dirs = super::registry_path();

        assert!(
            dirs.iter().all(|dir| !dir.to_string_lossy().contains('%')),
            "{dirs:?}"
        );
    }

    #[cfg(not(windows))]
    #[test]
    fn reads_no_registry_path_off_windows() {
        assert_eq!(super::registry_path(), Vec::<PathBuf>::new());
    }
}
