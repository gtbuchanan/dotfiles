//! `dsc-apply`: applies a DSC document and restarts the services it
//! reconfigured, in one elevated process. Each OS's DSC runner calls it
//! through sudo, which elevates once per call, so everything privileged in an
//! apply happens here. See docs/dsc.md.

mod services;

use clap::Parser;
use dotfiles_dsc_apply::{Dsc, Restart, apply, restart, search_path};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

/// The executables whose directories stay on the PATH dsc receives; every
/// other inherited directory is dropped, and a name found nowhere costs
/// nothing. The shell stands for the system directory. The OpenSSH resources'
/// manifests register only when `sshd` resolves on PATH. Outside Windows,
/// dsc-github-release-asset runs `curl` and `tar` by name, which macOS keeps
/// in a different directory from `sh`, and dsc-glibc-patch runs Termux's
/// `grun`. pwsh and Windows PowerShell stay off it: their discovery extensions
/// add seconds to every run and find nothing the documents use. See
/// docs/dsc.md.
#[cfg(windows)]
const REQUIRED: &[&str] = &["cmd", "sshd"];
#[cfg(not(windows))]
const REQUIRED: &[&str] = &["curl", "grun", "sh", "sshd", "tar"];

#[derive(Parser)]
#[command(name = "dsc-apply")]
struct Args {
    /// The dsc executable itself. dsc finds its resources in its own
    /// directory, which an elevated process can't reach through mise's shims
    #[arg(long, value_name = "PATH")]
    dsc: PathBuf,
    /// The rendered configuration document
    #[arg(long, value_name = "PATH")]
    document: PathBuf,
    /// A service that reads its configuration only at start, and the
    /// document's resources that configure it. A running service restarts
    /// when one of them changed
    #[arg(long, value_name = "SERVICE=RESOURCE,...")]
    restart: Vec<Restart>,
}

/// `dsc config set` on `document`, run by the `dsc` executable at `dsc`.
///
/// dsc runs its resources by bare name through PATH, where an elevated process
/// would find mise's shims, so dsc's own directory goes first. `resources`,
/// dsc-apply's own directory, comes next: the repo's own resources install
/// beside it, in a directory that may not be on PATH yet. Of the inherited
/// PATH, only the directories holding [`REQUIRED`] follow. See docs/dsc.md.
fn command(dsc: &Path, resources: Option<&Path>, document: &Path) -> Command {
    let mut command = Command::new(dsc);
    command
        .args(["--progress-format", "none", "config", "set", "--file"])
        .arg(document);
    let inherited: Vec<PathBuf> =
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect();
    let searched = search_path(
        dsc.parent(),
        resources,
        &inherited,
        REQUIRED,
        |dir, name| {
            dir.join(format!("{name}{}", std::env::consts::EXE_SUFFIX))
                .is_file()
        },
    );
    /* A directory holding the separator can't be joined; dsc then runs with
     * the inherited PATH, as it did before. */
    if let Ok(path) = std::env::join_paths(searched) {
        command.env("PATH", path);
    }
    command
}

/// `dsc` at a path, run as a child process, finding resources also in the
/// directory beside it.
struct Process(PathBuf, Option<PathBuf>);

impl Dsc for Process {
    fn set(&self, document: &Path) -> Result<String, String> {
        /* dsc writes its trace to stderr, which passes straight through. */
        let output = command(&self.0, self.1.as_deref(), document)
            .stdin(Stdio::null())
            .stderr(Stdio::inherit())
            .output()
            .map_err(|error| format!("couldn't run {}: {error}", self.0.display()))?;
        if !output.status.success() {
            return Err(format!(
                "dsc config set failed on {}: {}",
                document.display(),
                output.status
            ));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }
}

fn main() -> ExitCode {
    let args = Args::parse();
    let mut report = std::io::stdout();
    let resources = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf));
    let applied = apply(&Process(args.dsc, resources), &args.document, &mut report)
        .and_then(|changes| restart(&services::Native, &args.restart, &changes, &mut report));
    match applied {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("dsc-apply: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::command;
    use std::ffi::OsStr;
    use std::path::{Path, PathBuf};

    /// The directories `command` searches, in order, for what it runs by name.
    fn path_of(command: &std::process::Command) -> Vec<PathBuf> {
        let path = command
            .get_envs()
            .find(|(name, _)| *name == OsStr::new("PATH"))
            .and_then(|(_, value)| value)
            .map(OsStr::to_os_string)
            .or_else(|| std::env::var_os("PATH"))
            .unwrap_or_default();
        std::env::split_paths(&path).collect()
    }

    #[test]
    fn searches_dsc_s_own_directory_first() {
        let dsc = Path::new("tools").join("dsc").join("dsc.exe");

        let path = path_of(&command(&dsc, None, Path::new("admin.dsc.yaml")));

        assert_eq!(path.first(), Some(&Path::new("tools").join("dsc")));
    }

    #[test]
    fn searches_the_resource_directory_next() {
        let dsc = Path::new("tools").join("dsc").join("dsc.exe");
        let resources = Path::new("home").join(".local").join("bin");

        let path = path_of(&command(
            &dsc,
            Some(&resources),
            Path::new("admin.dsc.yaml"),
        ));

        assert_eq!(path.get(1), Some(&resources));
    }
}
