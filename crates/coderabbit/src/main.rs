//! Windows' `coderabbit`: forwards to the CLI inside WSL, handing over the
//! caller's repository.

#[cfg(windows)]
fn main() {
    use dotfiles_coderabbit::{environment, repo, wsl_args};
    use std::process::{Command, Stdio};

    /* A linked worktree's .git file names its gitdir in Windows form, which
     * git inside WSL can't resolve, so git resolves both paths here and the
     * CLI takes them from GIT_DIR and GIT_WORK_TREE. Outside a repository
     * rev-parse fails, and the CLI runs with nothing handed over. */
    let rev_parse = Command::new("git")
        .args(["rev-parse", "--show-toplevel", "--absolute-git-dir"])
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map_or_default(|output| output.stdout);

    ignore_interrupts();

    let status = Command::new("wsl.exe")
        .args(wsl_args(std::env::args_os().skip(1)))
        .envs(environment(
            &repo(&rev_parse),
            std::env::var_os("WSLENV").as_deref(),
        ))
        .status();

    match status {
        Ok(status) => std::process::exit(status.code().unwrap_or(1)),
        Err(error) => {
            eprintln!("coderabbit: can't run wsl.exe: {error}");
            std::process::exit(127);
        }
    }
}

/* Ctrl+C reaches every process on the console. Left to the default handler,
 * the forwarder dies at once and the prompt returns while wsl.exe is still
 * waiting on the CLI's cleanup, whose output then lands over the next command
 * line. A handler that claims the event keeps the forwarder waiting on
 * wsl.exe, which passes the interrupt on, so it exits with the CLI's status.
 * Failing to install one only brings back the default, so the error is
 * dropped. */
#[cfg(windows)]
fn ignore_interrupts() {
    let _ = ctrlc::set_handler(|| {});
}

#[cfg(not(windows))]
fn main() {
    eprintln!("coderabbit: this forwarder runs on Windows only");
    std::process::exit(1);
}
