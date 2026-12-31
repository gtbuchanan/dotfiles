//! `dsc-apply`: applies a DSC document and restarts the services it
//! reconfigured, in one elevated process. Each OS's DSC runner calls it
//! through sudo, which elevates once per call, so everything privileged in an
//! apply happens here. See docs/dsc.md.

mod services;

use clap::Parser;
use dotfiles_dsc_apply::{Dsc, Restart, apply, relayed, restart};
use std::ffi::{OsStr, OsString};
use std::io::{BufRead, BufReader, Read};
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
    /// A program whose directories are dropped from the PATH dsc inherits,
    /// so a discovery extension that runs it is skipped. dsc's directory and
    /// the resource directories stay
    #[arg(long, value_name = "PROGRAM")]
    hide: Vec<OsString>,
    /// A directory of resources installed apart from dsc-apply, such as one
    /// mise installs. dsc searches each after dsc-apply's own directory
    #[arg(long, value_name = "DIR")]
    resources: Vec<PathBuf>,
}

/// The directories dsc finds resources in besides its own: `own`, the one
/// holding dsc-apply, then `extra` in the order given.
fn resource_dirs(own: Option<PathBuf>, extra: Vec<PathBuf>) -> Vec<PathBuf> {
    own.into_iter().chain(extra).collect()
}

/// `dsc config set` on `document`, run by the `dsc` executable at `dsc`.
///
/// dsc runs its resources by bare name through PATH, where an elevated process
/// would find mise's shims, so dsc's own directory goes first. `resources`
/// come next: dsc-apply's own directory, where the repo's own resources
/// install in a directory that may not be on PATH yet, then each `--resources`
/// directory. See docs/dsc.md.
fn command(dsc: &Path, resources: &[PathBuf], document: &Path, hide: &[OsString]) -> Command {
    let mut command = Command::new(dsc);
    command
        .args([
            "--trace-level",
            "info",
            "--trace-format",
            "json",
            "--progress-format",
            "none",
            "config",
            "set",
            "--file",
        ])
        .arg(document);
    let inherited = std::env::var_os("PATH").unwrap_or_default();
    let holds_hidden = |dir: &Path| hide.iter().any(|program| dir.join(program).is_file());
    let search = search(dsc, resources, &inherited, holds_hidden);
    for program in hide {
        if !search.hidden.iter().any(|dir| dir.join(program).is_file()) {
            eprintln!(
                "dsc-apply: no PATH directory holds {}",
                program.to_string_lossy()
            );
        }
    }
    for dir in &search.hidden {
        eprintln!("dsc-apply: hiding {} from dsc", dir.display());
    }
    /* A directory holding the separator can't be joined; dsc then runs with
     * the inherited PATH, as it did before. */
    if let Ok(path) = std::env::join_paths(&search.searched) {
        command.env("PATH", path);
    }
    command
}

/// The PATH dsc receives, and the inherited directories kept off it.
struct Search {
    /// The directories dsc searches, in order.
    searched: Vec<PathBuf>,
    /// The inherited directories hidden from dsc.
    hidden: Vec<PathBuf>,
}

/// `dsc`'s own directory, then `resources`, then each of `inherited` that
/// `hidden` doesn't reject. An empty entry is never rejected: it would be
/// checked against the working directory.
fn search(
    dsc: &Path,
    resources: &[PathBuf],
    inherited: &OsStr,
    hidden: impl Fn(&Path) -> bool,
) -> Search {
    let (rejected, kept): (Vec<PathBuf>, Vec<PathBuf>) = std::env::split_paths(inherited)
        .partition(|dir| !dir.as_os_str().is_empty() && hidden(dir));
    Search {
        searched: dsc
            .parent()
            .map(Path::to_path_buf)
            .into_iter()
            .chain(resources.iter().cloned())
            .chain(kept)
            .collect(),
        hidden: rejected,
    }
}

/// Shows the lines of dsc's trace on `stderr` that `relayed` keeps, given
/// the programs `hidden` from dsc, as they arrive. It reads to the end whatever a line holds, since dsc blocks on a
/// full pipe once nothing drains it.
fn relay(stderr: impl Read, hidden: &[String]) {
    let mut reader = BufReader::new(stderr);
    let mut line = Vec::new();
    while reader
        .read_until(b'\n', &mut line)
        .is_ok_and(|read| read > 0)
    {
        if let Some(shown) = relayed(String::from_utf8_lossy(&line).trim_end(), hidden) {
            eprintln!("{shown}");
        }
        line.clear();
    }
}

/// `dsc` at a path, run as a child process, finding resources also in the
/// given directories, and not finding the programs hidden from it.
struct Process(PathBuf, Vec<PathBuf>, Vec<OsString>);

impl Dsc for Process {
    fn set(&self, document: &Path) -> Result<String, String> {
        let mut child = command(&self.0, &self.1, document, &self.2)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| format!("couldn't run {}: {error}", self.0.display()))?;
        let hidden: Vec<String> = self
            .2
            .iter()
            .map(|program| program.to_string_lossy().into_owned())
            .collect();
        let trace = child
            .stderr
            .take()
            .map(|stderr| std::thread::spawn(move || relay(stderr, &hidden)));
        let output = child
            .wait_with_output()
            .map_err(|error| format!("couldn't run {}: {error}", self.0.display()))?;
        if let Some(trace) = trace {
            let _ = trace.join();
        }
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
    let own = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf));
    let resources = resource_dirs(own, args.resources);
    let applied = apply(
        &Process(args.dsc, resources, args.hide),
        &args.document,
        &mut report,
    )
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
    use super::{command, resource_dirs, search};
    use std::ffi::{OsStr, OsString};
    use std::path::{Path, PathBuf};

    /// `dirs` joined as PATH joins them on this OS.
    fn path(dirs: &[&str]) -> OsString {
        std::env::join_paths(dirs).unwrap()
    }

    #[test]
    fn drops_an_inherited_directory_holding_a_hidden_program() {
        let dsc = Path::new("tools").join("dsc").join("dsc.exe");

        let dirs = search(&dsc, &[], &path(&["a", "ps", "b"]), |dir| {
            dir == Path::new("ps")
        })
        .searched;

        assert_eq!(
            dirs,
            [Path::new("tools").join("dsc"), "a".into(), "b".into()]
        );
    }

    /* An empty entry would be checked against the working directory, so
     * whether it was dropped would depend on where dsc-apply ran. */
    #[test]
    fn keeps_an_empty_inherited_entry() {
        let dsc = Path::new("tools").join("dsc").join("dsc.exe");

        let dirs = search(&dsc, &[], &path(&["a", "", "b"]), |_| true).searched;

        assert_eq!(dirs, [Path::new("tools").join("dsc"), PathBuf::new()]);
    }

    /* dsc and the repo's resources must stay reachable whatever is hidden. */
    #[test]
    fn keeps_dsc_s_directory_and_the_resource_directory_whatever_they_hold() {
        let dsc = Path::new("tools").join("dsc").join("dsc.exe");
        let resources = Path::new("home").join("bin");

        let dirs = search(
            &dsc,
            std::slice::from_ref(&resources),
            &path(&["a"]),
            |_| true,
        )
        .searched;

        assert_eq!(dirs, [Path::new("tools").join("dsc"), resources]);
    }

    #[test]
    fn finds_resources_in_dsc_apply_s_directory_then_each_one_given() {
        let dirs = resource_dirs(
            Some("bin".into()),
            vec!["mise/dscar-fs".into(), "mise/dscar-font".into()],
        );

        assert_eq!(
            dirs,
            [
                PathBuf::from("bin"),
                "mise/dscar-fs".into(),
                "mise/dscar-font".into()
            ]
        );
    }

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

        let path = path_of(&command(&dsc, &[], Path::new("admin.dsc.yaml"), &[]));

        assert_eq!(path.first(), Some(&Path::new("tools").join("dsc")));
    }

    #[test]
    fn searches_the_resource_directory_next() {
        let dsc = Path::new("tools").join("dsc").join("dsc.exe");
        let resources = Path::new("home").join(".local").join("bin");

        let path = path_of(&command(
            &dsc,
            std::slice::from_ref(&resources),
            Path::new("admin.dsc.yaml"),
            &[],
        ));

        assert_eq!(path.get(1), Some(&resources));
    }
}
