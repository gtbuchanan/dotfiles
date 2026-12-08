//! What every Termux wrapper does around the command it wraps: find Termux's
//! prefix, run a step whose failure ends the wrapper, and hand the process
//! over to the wrapped command.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitStatus;

/// Where Termux installs itself when nothing names the prefix.
pub const DEFAULT_PREFIX: &str = "/data/data/com.termux/files/usr";

/// Termux's prefix from `TERMUX__PREFIX`, then `PREFIX`, skipping an empty
/// one as `${TERMUX__PREFIX:-$PREFIX}` does.
#[must_use]
pub fn prefix_from(termux_prefix: Option<OsString>, prefix: Option<OsString>) -> PathBuf {
    [termux_prefix, prefix]
        .into_iter()
        .flatten()
        .find(|value| !value.is_empty())
        .map_or_else(|| PathBuf::from(DEFAULT_PREFIX), PathBuf::from)
}

/// Termux's prefix from the environment.
#[must_use]
pub fn prefix() -> PathBuf {
    prefix_from(
        std::env::var_os("TERMUX__PREFIX"),
        std::env::var_os("PREFIX"),
    )
}

/// The executable `name` in the prefix's `bin`.
#[must_use]
pub fn bin(prefix: &Path, name: &str) -> PathBuf {
    prefix.join("bin").join(name)
}

/// The exit code a shell would report for a child that ended with `status`:
/// its own code, or 128 plus the signal that ended it.
#[must_use]
pub fn exit_code(status: ExitStatus) -> i32 {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(signal) = status.signal() {
            return 128 + signal;
        }
    }
    status.code().unwrap_or(1)
}

/// Runs `command`, ending this process the way a shell's `command || exit`
/// would when it fails: with its exit code, or 127 when it can't start.
pub fn run_or_exit(command: &mut std::process::Command, name: &str) {
    match command.status() {
        Ok(status) if status.success() => {}
        Ok(status) => std::process::exit(exit_code(status)),
        Err(error) => {
            eprintln!("{name}: {error}");
            std::process::exit(127);
        }
    }
}

/// Replaces this process with `command`, as a shell's `exec` does. Returns
/// only by exiting, with 127 when the command isn't found and 126 otherwise.
#[cfg(unix)]
pub fn exec(command: &mut std::process::Command, name: &str) -> ! {
    use std::os::unix::process::CommandExt;
    let error = command.exec();
    eprintln!("{name}: {error}");
    std::process::exit(if error.kind() == std::io::ErrorKind::NotFound {
        127
    } else {
        126
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_termux_prefix() {
        assert_eq!(
            prefix_from(Some("/termux".into()), Some("/plain".into())),
            PathBuf::from("/termux"),
        );
    }

    #[test]
    fn falls_back_to_prefix() {
        assert_eq!(
            prefix_from(None, Some("/plain".into())),
            PathBuf::from("/plain")
        );
    }

    #[test]
    fn falls_back_to_termux_default_path() {
        assert_eq!(prefix_from(None, None), PathBuf::from(DEFAULT_PREFIX));
    }

    #[test]
    fn skips_an_empty_termux_prefix() {
        assert_eq!(
            prefix_from(Some("".into()), Some("/plain".into())),
            PathBuf::from("/plain"),
        );
    }

    #[test]
    fn names_an_executable_in_the_prefix_bin() {
        assert_eq!(
            bin(&PathBuf::from("/termux"), "docker"),
            PathBuf::from("/termux/bin/docker"),
        );
    }

    #[cfg(unix)]
    fn sh(script: &str) -> ExitStatus {
        std::process::Command::new("sh")
            .args(["-c", script])
            .status()
            .unwrap()
    }

    #[cfg(unix)]
    #[test]
    fn reports_the_code_a_child_exited_with() {
        assert_eq!(exit_code(sh("exit 3")), 3);
    }

    #[cfg(unix)]
    #[test]
    fn reports_zero_for_a_child_that_succeeded() {
        assert_eq!(exit_code(sh("exit 0")), 0);
    }

    // A shell reports 128 plus the signal for a child a signal ended.
    #[cfg(unix)]
    #[test]
    fn reports_128_plus_the_signal_that_ended_a_child() {
        assert_eq!(exit_code(sh("kill -TERM $$")), 128 + 15);
    }
}
