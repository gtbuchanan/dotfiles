//! The command-line contract every command-based DSC resource shares: dsc
//! runs it as `get`, `test` or `set` with the instance as JSON in `--input`,
//! and reads the state it reports back as JSON on stdout. Nothing here knows
//! what a resource manages: each resource crate implements `Resource` and
//! hands it to `run`.

use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use serde::{Serialize, de::DeserializeOwned};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
struct Args {
    #[command(subcommand)]
    operation: Operation,
}

#[derive(Subcommand)]
enum Operation {
    /// Reports the instance's current state
    Get {
        #[arg(long)]
        input: String,
    },
    /// Reports the current state and whether it is the desired one
    Test {
        #[arg(long)]
        input: String,
    },
    /// Puts the system in the instance's desired state and reports the result
    Set {
        #[arg(long)]
        input: String,
    },
}

/// A DSC resource's operations on one instance. Each returns the state to
/// report, which `test` marks with whether it is the desired one.
pub trait Resource {
    type Instance: DeserializeOwned + Serialize;

    /// The instance's current state.
    ///
    /// # Errors
    ///
    /// When the state can't be read.
    fn get(&self, instance: &Self::Instance) -> Result<Self::Instance, String>;

    /// The instance's current state, and whether it is the desired one.
    ///
    /// # Errors
    ///
    /// When the state can't be read.
    fn test(&self, instance: &Self::Instance) -> Result<Self::Instance, String>;

    /// Puts the system in the instance's desired state, and reports the
    /// state that results.
    ///
    /// # Errors
    ///
    /// When the state can't be read or changed.
    fn set(&self, instance: &Self::Instance) -> Result<Self::Instance, String>;
}

/// Runs `resource` on the operation and instance dsc passed, printing the
/// state it reports. An error goes to stderr behind `name`.
pub fn run(name: &'static str, resource: &impl Resource) -> ExitCode {
    let matches = Args::command().name(name).get_matches();
    let operation = Args::from_arg_matches(&matches)
        .unwrap_or_else(|error| error.exit())
        .operation;
    let reported = match operation {
        Operation::Get { input } => parse(&input).and_then(|instance| resource.get(&instance)),
        Operation::Test { input } => parse(&input).and_then(|instance| resource.test(&instance)),
        Operation::Set { input } => parse(&input).and_then(|instance| resource.set(&instance)),
    };
    match reported.and_then(|state| {
        serde_json::to_string(&state).map_err(|error| format!("couldn't report the state: {error}"))
    }) {
        Ok(json) => {
            println!("{json}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{name}: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Reports `message` to dsc as a warning: a JSON line on stderr, which dsc
/// logs at warning level without failing the resource.
pub fn warn(message: &str) {
    eprintln!("{}", warning(message));
}

fn warning(message: &str) -> String {
    serde_json::json!({ "warn": message }).to_string()
}

fn parse<T: DeserializeOwned>(input: &str) -> Result<T, String> {
    serde_json::from_str(input).map_err(|error| format!("invalid instance: {error}"))
}

/// `program` as PATH resolves it, or on Windows, as the registry's machine
/// and user PATH resolve it; `None` where neither holds it.
///
/// dsc hands every resource the PATH it started with, so a program a
/// resource earlier in the same run installed sits only in the registry.
#[must_use]
pub fn find(program: &str) -> Option<PathBuf> {
    find_with(program, registry_path)
}

/// `program` as PATH resolves it, or, failing that, as the directories
/// `gained` returns resolve it; `None` where neither holds it. `gained`
/// runs only when PATH misses.
pub fn find_with(program: &str, gained: impl FnOnce() -> Vec<PathBuf>) -> Option<PathBuf> {
    which::which(program).ok().or_else(|| {
        let paths = std::env::join_paths(gained()).ok()?;
        let cwd = std::env::current_dir().ok()?;
        which::which_in(program, Some(paths), cwd).ok()
    })
}

/// The machine PATH then the user PATH, expanded, as Windows builds a new
/// process's PATH. An unreadable variable contributes nothing.
#[cfg(windows)]
fn registry_path() -> Vec<PathBuf> {
    use dotfiles_win_env::{Scope, expand, read};

    [Scope::AllUsers, Scope::CurrentUser]
        .into_iter()
        .flat_map(|scope| read(scope, "Path").unwrap_or_default())
        .map(|entry| PathBuf::from(expand(&entry)))
        .collect()
}

/// Nothing: only Windows keeps a PATH in a registry.
#[cfg(not(windows))]
fn registry_path() -> Vec<PathBuf> {
    Vec::new()
}

/// A serde `default` of true, for a property such as `_exist` that DSC
/// treats as true when an instance leaves it out:
/// `#[serde(default = "dotfiles_dsc_resource::default_true")]`.
#[must_use]
pub const fn default_true() -> bool {
    true
}

/// A serde `skip_serializing_if` that leaves out a property at true, its
/// default, so `_exist` is reported only when it's false:
/// `#[serde(skip_serializing_if = "dotfiles_dsc_resource::is_true")]`.
/// It takes a reference because serde passes one.
#[must_use]
pub const fn is_true(value: &bool) -> bool {
    *value
}

#[cfg(test)]
mod tests {
    use super::find_with;
    use std::fs;
    use std::path::{Path, PathBuf};

    /// A name no PATH holds, so only the gained directories can serve it.
    const PROGRAM: &str = "dotfiles-dsc-resource-find-test";

    /// Writes an executable `PROGRAM` into `dir`, with the suffix and mode
    /// each OS needs for `which` to take it.
    fn executable(dir: &Path) -> PathBuf {
        let path = dir.join(format!("{PROGRAM}{}", std::env::consts::EXE_SUFFIX));
        fs::write(&path, "").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }
        path
    }

    #[test]
    fn finds_a_program_only_a_gained_directory_holds() {
        let dir = tempfile::tempdir().unwrap();
        let expected = executable(dir.path());

        let found = find_with(PROGRAM, || vec![dir.path().to_path_buf()]);

        assert_eq!(
            found.map(|path| fs::canonicalize(path).unwrap()),
            Some(fs::canonicalize(expected).unwrap())
        );
    }

    #[test]
    fn finds_nothing_where_no_directory_holds_the_program() {
        let dir = tempfile::tempdir().unwrap();

        assert_eq!(find_with(PROGRAM, || vec![dir.path().to_path_buf()]), None);
    }

    /* The registry read costs a process start nothing when PATH already
     * serves, which is every run but the first. */
    #[test]
    fn reads_no_gained_directories_when_path_holds_the_program() {
        let mut asked = false;

        let _ = find_with("cargo", || {
            asked = true;
            Vec::new()
        });

        assert!(!asked);
    }

    /* Windows stores its own directory in the machine PATH as
     * %SystemRoot%\system32, so it shows both that the registry was read and
     * that the entry was expanded. */
    #[cfg(windows)]
    #[test]
    fn reads_the_machine_path_from_the_registry() {
        let system = PathBuf::from(std::env::var("SystemRoot").unwrap()).join("System32");

        let dirs = super::registry_path();

        assert!(
            dirs.iter()
                .any(|dir| dir.as_os_str().eq_ignore_ascii_case(system.as_os_str())),
            "{dirs:?}"
        );
    }

    #[cfg(windows)]
    #[test]
    fn leaves_no_registry_path_entry_unexpanded() {
        let dirs = super::registry_path();

        assert!(
            dirs.iter().all(|dir| !dir.to_string_lossy().contains('%')),
            "{dirs:?}"
        );
    }

    #[cfg(not(windows))]
    #[test]
    fn reads_no_registry_path_off_windows() {
        assert_eq!(super::registry_path(), Vec::<PathBuf>::new());
    }
}
