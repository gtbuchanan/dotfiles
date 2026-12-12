//! The hooks' side effects, around the decisions the library makes.

pub mod post_start;
pub mod pre_start;

use std::process::{Command, Stdio};

/// `name` as a command, when it is on PATH. `Command` would search System32
/// first on Windows and find only `.exe` there, and pnpm and npm are `.cmd`
/// shims, so `which` resolves it on PATH by `PATHEXT`.
fn program(name: &str) -> Option<Command> {
    which::which(name).ok().map(Command::new)
}

/// Whether `command` succeeds, with its output discarded.
fn succeeds(command: &mut Command) -> bool {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// `command`'s standard output when it succeeds, with its errors discarded.
fn stdout(command: &mut Command) -> Option<String> {
    let output = command
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}
