//! Running `claude`.

use std::process::Command;

/// Runs `claude` with `args` and returns what it printed, keeping it off this
/// process's stdout, which dsc reads as the result. `claude` is found through
/// PATH as `which` resolves it, so a `claude.exe` serves on Windows.
///
/// # Errors
///
/// When `claude` can't be found or run, or exits unsuccessfully.
pub fn run<S: AsRef<str>>(args: &[S]) -> Result<String, String> {
    let program =
        which::which("claude").map_err(|error| format!("couldn't find claude: {error}"))?;
    let mut command = Command::new(program);
    command.args(args.iter().map(AsRef::as_ref));
    /* On Android, `claude` can signal its whole process group as it exits,
     * which would take this process and dsc with it. */
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    let output = command
        .output()
        .map_err(|error| format!("couldn't run claude: {error}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(format!(
            "claude {} failed: {}",
            args.iter().map(AsRef::as_ref).collect::<Vec<_>>().join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}
