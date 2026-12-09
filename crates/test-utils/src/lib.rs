//! Fixtures for testing a built wrapper in a temporary directory, against
//! stub commands where the platform can run them.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

/* A child forked while another thread holds a stub open for writing keeps
 * that descriptor until it execs, and exec of a file open for writing fails
 * with ETXTBSY. Writing a stub and spawning a child take this lock, so no
 * fork overlaps a write.
 */
static SPAWN: Mutex<()> = Mutex::new(());

fn spawn_lock() -> MutexGuard<'static, ()> {
    SPAWN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A temporary directory, removed when dropped.
pub struct Sandbox {
    root: PathBuf,
}

impl Sandbox {
    /// Creates an empty sandbox, unique to this process and call. A
    /// directory a killed run left under the same name is cleared first.
    ///
    /// # Panics
    ///
    /// When the directory can't be created.
    #[must_use]
    pub fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "dotfiles-sandbox-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed),
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        Self { root }
    }

    /// The sandbox's root directory.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Writes an executable shell script at `relative`, creating its parent
    /// directories. Termux has no /bin/sh, so the shebang names the sh on
    /// PATH.
    ///
    /// # Panics
    ///
    /// When PATH holds no sh, or the script can't be written.
    #[cfg(unix)]
    pub fn stub(&self, relative: &str, body: &str) {
        use std::os::unix::fs::PermissionsExt;

        let sh = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
            .map(|dir| dir.join("sh"))
            .find(|candidate| candidate.is_file())
            .expect("an sh on PATH");
        let path = self.root.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let _lock = spawn_lock();
        fs::write(&path, format!("#!{}\n{body}", sh.display())).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// Copies the executable `from` to `relative`, creating its parent
    /// directories, under the lock that keeps forks clear of stub writes.
    ///
    /// # Panics
    ///
    /// When `from` can't be copied.
    pub fn copy_executable(&self, from: &Path, relative: &str) {
        let path = self.root.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let _lock = spawn_lock();
        fs::copy(from, path).unwrap();
    }

    /// Runs `command` to completion and collects its output, spawning it
    /// under the lock that keeps forks clear of stub writes. The command, and
    /// every stub it runs, sees the sandbox's root as `SANDBOX`, so a stub
    /// writes under `"$SANDBOX"` with no path pasted into its script.
    ///
    /// # Panics
    ///
    /// When the command can't be spawned or waited on.
    #[must_use]
    pub fn output(&self, command: &mut Command) -> Output {
        self.output_with_stdin(command, &[])
    }

    /// As [`Sandbox::output`], with `stdin` written to the command's
    /// standard input once it has started.
    ///
    /// # Panics
    ///
    /// When the command can't be spawned, written to, or waited on.
    #[must_use]
    pub fn output_with_stdin(&self, command: &mut Command, stdin: &[u8]) -> Output {
        use std::io::Write;
        let mut child = {
            let _lock = spawn_lock();
            command
                .env("SANDBOX", &self.root)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap()
        };
        /* A child that exits before reading its input breaks the pipe, and
         * panicking on that would hide its own exit status and stderr. */
        if let Err(error) = child.stdin.take().unwrap().write_all(stdin) {
            assert_eq!(error.kind(), std::io::ErrorKind::BrokenPipe, "{error}");
        }
        child.wait_with_output().unwrap()
    }

    /// Runs `spawning`, code under test that starts processes itself, under
    /// the lock that keeps forks clear of stub writes. Without it, a fork
    /// there can hold another test's stub open for writing, and that test's
    /// exec of it fails with ETXTBSY.
    pub fn spawning<T>(&self, spawning: impl FnOnce() -> T) -> T {
        let _lock = spawn_lock();
        spawning()
    }

    /// PATH with the sandbox's `relative` directory searched first.
    ///
    /// # Panics
    ///
    /// When a PATH entry holds the separator character.
    #[must_use]
    pub fn path_with(&self, relative: &str) -> OsString {
        std::env::join_paths(std::iter::once(self.root.join(relative)).chain(
            std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()),
        ))
        .unwrap()
    }

    /// The contents of `relative`, or `None` when nothing wrote it.
    #[must_use]
    pub fn read(&self, relative: &str) -> Option<String> {
        fs::read_to_string(self.root.join(relative)).ok()
    }

    /// Whether anything wrote `relative`.
    #[must_use]
    pub fn exists(&self, relative: &str) -> bool {
        self.root.join(relative).exists()
    }
}

impl Default for Sandbox {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::Sandbox;

    #[test]
    fn copies_an_executable_that_runs() {
        let sandbox = Sandbox::new();
        sandbox.stub("from/hello", "echo hello");

        sandbox.copy_executable(&sandbox.root().join("from/hello"), "to/hello");

        let stdout = sandbox.spawning(|| {
            std::process::Command::new(sandbox.root().join("to/hello"))
                .output()
                .ok()
                .map(|output| output.stdout)
        });
        assert_eq!(stdout.as_deref(), Some(&b"hello\n"[..]));
    }
}
