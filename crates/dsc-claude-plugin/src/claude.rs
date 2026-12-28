//! Running `claude`.

use crate::error::Error;
use std::process::Command;

/// Runs `claude` with `args` and returns what it printed, keeping it off this
/// process's stdout, which dsc reads as the result. `claude` is found through
/// PATH as `which` resolves it, so a `claude.exe` serves on Windows.
///
/// # Errors
///
/// When `claude` can't be found or run, or exits unsuccessfully.
pub fn run<S: AsRef<str>>(args: &[S]) -> Result<String, Error> {
    let program = which::which("claude").map_err(|source| Error::ClaudeMissing { source })?;
    let mut command = Command::new(program);
    command.args(args.iter().map(AsRef::as_ref));
    /* On Android, `claude` can signal its whole process group as it exits,
     * which would take this process and dsc with it. */
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    let output = command
        .output()
        .map_err(|source| Error::ClaudeUnrunnable { source })?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(Error::ClaudeFailed {
            args: args.iter().map(|arg| arg.as_ref().to_owned()).collect(),
            printed: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        })
    }
}
