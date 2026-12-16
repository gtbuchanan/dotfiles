//! `dsc-apply`: applies a DSC document in one elevated process. Each OS's DSC
//! runner calls it through sudo, which elevates once per call, so everything
//! privileged in an apply happens here. See docs/dsc.md.

use clap::Parser;
use dotfiles_dsc_apply::{Dsc, apply};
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
    match apply(&Process(args.dsc), &args.document, &mut std::io::stdout()) {
        Ok(_) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("dsc-apply: {error}");
            ExitCode::FAILURE
        }
    }
}
