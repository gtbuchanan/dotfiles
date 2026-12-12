//! Finding a program on PATH the way a shell would.

use std::path::{Path, PathBuf};

/// The suffixes a program's file may carry. `Command` appends only `.exe` on
/// Windows, where pnpm and npm are `.cmd` shims.
#[cfg(windows)]
const EXTENSIONS: &[&str] = &[".exe", ".cmd", ".bat"];
#[cfg(not(windows))]
const EXTENSIONS: &[&str] = &[""];

/// The first executable file named `name` plus one of `extensions`, searching
/// `dirs` in order and each extension within a directory.
pub fn find<I>(name: &str, dirs: I, extensions: &[&str]) -> Option<PathBuf>
where
    I: IntoIterator<Item = PathBuf>,
{
    dirs.into_iter().find_map(|dir| {
        extensions
            .iter()
            .map(|extension| dir.join(format!("{name}{extension}")))
            .find(|path| executable(path))
    })
}

/// `name` found on this process's PATH.
#[must_use]
pub fn on_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    find(name, std::env::split_paths(&path), EXTENSIONS)
}

#[cfg(unix)]
fn executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata()
        .is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn executable(path: &Path) -> bool {
    path.is_file()
}

#[cfg(test)]
mod tests {
    use super::find;
    use dotfiles_test_utils::Sandbox;
    use std::path::PathBuf;

    fn file(sandbox: &Sandbox, relative: &str) -> PathBuf {
        let path = sandbox.root().join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        path
    }

    #[test]
    fn finds_a_program_in_the_first_directory_holding_it() {
        let sandbox = Sandbox::new();
        let first = file(&sandbox, "a/mise");
        file(&sandbox, "b/mise");
        let dirs = [sandbox.root().join("a"), sandbox.root().join("b")];
        assert_eq!(find("mise", dirs, &[""]), Some(first));
    }

    #[test]
    fn finds_a_program_by_a_later_extension() {
        let sandbox = Sandbox::new();
        let shim = file(&sandbox, "bin/pnpm.cmd");
        assert_eq!(
            find("pnpm", [sandbox.root().join("bin")], &[".exe", ".cmd"]),
            Some(shim)
        );
    }

    #[test]
    fn prefers_an_earlier_directory_over_an_earlier_extension() {
        let sandbox = Sandbox::new();
        let shim = file(&sandbox, "a/pnpm.cmd");
        file(&sandbox, "b/pnpm.exe");
        let dirs = [sandbox.root().join("a"), sandbox.root().join("b")];
        assert_eq!(find("pnpm", dirs, &[".exe", ".cmd"]), Some(shim));
    }

    #[test]
    fn finds_nothing_where_no_directory_holds_it() {
        let sandbox = Sandbox::new();
        file(&sandbox, "bin/npm");
        assert_eq!(find("mise", [sandbox.root().join("bin")], &[""]), None);
    }

    #[test]
    fn skips_a_directory_of_the_same_name() {
        let sandbox = Sandbox::new();
        std::fs::create_dir_all(sandbox.root().join("a/mise")).unwrap();
        let program = file(&sandbox, "b/mise");
        let dirs = [sandbox.root().join("a"), sandbox.root().join("b")];
        assert_eq!(find("mise", dirs, &[""]), Some(program));
    }

    #[cfg(unix)]
    #[test]
    fn skips_a_file_that_is_not_executable() {
        let sandbox = Sandbox::new();
        std::fs::create_dir_all(sandbox.root().join("a")).unwrap();
        std::fs::write(sandbox.root().join("a/mise"), "").unwrap();
        let program = file(&sandbox, "b/mise");
        let dirs = [sandbox.root().join("a"), sandbox.root().join("b")];
        assert_eq!(find("mise", dirs, &[""]), Some(program));
    }
}
