//! The Visual Studio installer's command line, and what its exit code means.

use crate::unsettled::Unsettled;

/// The exit code with which the installer reports success that needs a
/// restart, Windows' `ERROR_SUCCESS_REBOOT_REQUIRED`.
const REBOOT_REQUIRED: i32 = 3010;

/// The arguments to the installer that settle `unsettled` in the
/// installation at `path`, all in one unattended run.
#[must_use]
pub fn modify_args(path: &str, unsettled: &Unsettled) -> Vec<String> {
    let flag = match unsettled {
        Unsettled::Missing(_) => "--add",
        Unsettled::Present(_) => "--remove",
    };
    ["modify", "--installPath", path]
        .into_iter()
        .map(str::to_owned)
        .chain(
            unsettled
                .items()
                .iter()
                .flat_map(|id| [flag.to_owned(), id.clone()]),
        )
        .chain(["--quiet".to_owned(), "--norestart".to_owned()])
        .collect()
}

/// How an installer run that exited ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Modified {
    Done,
    /// The components are in, but take effect after a restart.
    RebootRequired,
}

/// What the installer's exit `code` means; `None` where a signal ended it.
/// `stdout` and `stderr` are what it printed, for the error.
///
/// # Errors
///
/// When the code is a failure.
pub fn modified(code: Option<i32>, stdout: &str, stderr: &str) -> Result<Modified, String> {
    match code {
        Some(0) => Ok(Modified::Done),
        Some(REBOOT_REQUIRED) => Ok(Modified::RebootRequired),
        Some(code) => Err(failure(
            &format!("failed with exit code {code}"),
            stdout,
            stderr,
        )),
        None => Err(failure("was ended by a signal", stdout, stderr)),
    }
}

/// The error for an installer run that `ended` as it did, carrying what it
/// printed. Its own detail goes to log files rather than to the console
/// under `--quiet`, so the error names where they are. Stdout stands in
/// where stderr is empty.
fn failure(ended: &str, stdout: &str, stderr: &str) -> String {
    let printed = if stderr.trim().is_empty() {
        stdout.trim()
    } else {
        stderr.trim()
    };
    let printed = if printed.is_empty() {
        String::new()
    } else {
        format!(": {printed}")
    };
    format!(
        "the Visual Studio installer {ended}{printed} (its logs are the dd_*.log files in %TEMP%)"
    )
}

#[cfg(test)]
mod tests {
    use super::{Modified, modified, modify_args};
    use crate::unsettled::Unsettled;

    fn ids(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|&id| id.to_owned()).collect()
    }

    #[test]
    fn adds_each_missing_component_quietly() {
        assert_eq!(
            modify_args("C:\\VS", &Unsettled::Missing(ids(&["A", "B"]))),
            ids(&[
                "modify",
                "--installPath",
                "C:\\VS",
                "--add",
                "A",
                "--add",
                "B",
                "--quiet",
                "--norestart",
            ])
        );
    }

    #[test]
    fn removes_each_present_component_quietly() {
        assert_eq!(
            modify_args("C:\\VS", &Unsettled::Present(ids(&["A"]))),
            ids(&[
                "modify",
                "--installPath",
                "C:\\VS",
                "--remove",
                "A",
                "--quiet",
                "--norestart",
            ])
        );
    }

    #[test]
    fn reads_exit_code_zero_as_done() {
        assert_eq!(modified(Some(0), "", ""), Ok(Modified::Done));
    }

    #[test]
    fn reads_exit_code_3010_as_needing_a_restart() {
        assert_eq!(modified(Some(3010), "", ""), Ok(Modified::RebootRequired));
    }

    #[test]
    fn reads_another_exit_code_as_a_failure() {
        assert!(modified(Some(1), "", "").is_err());
    }

    #[test]
    fn reads_an_installer_ended_by_a_signal_as_a_failure() {
        assert!(modified(None, "", "").is_err());
    }

    #[test]
    fn carries_what_the_installer_printed_to_stderr() {
        assert_eq!(
            modified(Some(8006), "progress\n", "  Visual Studio is running\n"),
            Err(
                "the Visual Studio installer failed with exit code 8006: Visual Studio is running (its logs are the dd_*.log files in %TEMP%)"
                    .to_owned()
            )
        );
    }

    #[test]
    fn carries_stdout_where_stderr_is_empty() {
        assert_eq!(
            modified(Some(8006), "the installer needs an update\n", ""),
            Err(
                "the Visual Studio installer failed with exit code 8006: the installer needs an update (its logs are the dd_*.log files in %TEMP%)"
                    .to_owned()
            )
        );
    }

    #[test]
    fn points_at_the_logs_when_the_installer_printed_nothing() {
        assert_eq!(
            modified(Some(1), "", ""),
            Err(
                "the Visual Studio installer failed with exit code 1 (its logs are the dd_*.log files in %TEMP%)"
                    .to_owned()
            )
        );
    }
}
