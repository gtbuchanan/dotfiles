//! `dsc-apply`: applies a DSC document and restarts the services it
//! reconfigured, in one elevated process. Each OS's DSC runner calls it
//! through sudo, which elevates once per call, so everything privileged in an
//! apply happens here. See docs/dsc.md.

mod services;

use clap::Parser;
use dotfiles_dsc_apply::{Dsc, Restart, apply, restart};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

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

/// `dsc` at a path, run as a child process.
struct Process(PathBuf);

impl Dsc for Process {
    fn set(&self, document: &Path) -> Result<String, String> {
        /* dsc writes its trace to stderr, which passes straight through. */
        let output = Command::new(&self.0)
            .args(["--progress-format", "none", "config", "set", "--file"])
            .arg(document)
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
    let applied = apply(&Process(args.dsc), &args.document, &mut report)
        .and_then(|changes| restart(&services::Native, &args.restart, &changes, &mut report));
    match applied {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("dsc-apply: {error}");
            ExitCode::FAILURE
        }
    }
}
