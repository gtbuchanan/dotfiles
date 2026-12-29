//! The command-line contract every command-based DSC resource shares: dsc
//! runs it as `get`, `test` or `set` with the instance as JSON in `--input`,
//! and reads the state it reports back as JSON on stdout. Nothing here knows
//! what a resource manages: each resource crate implements `Resource` and
//! hands it to `run`.

use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use serde::{Serialize, de::DeserializeOwned};
use std::process::ExitCode;

pub mod manifest;

pub use manifest::Manifest;
pub use properties::{Exist, InDesiredState};

mod properties;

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
    /// Prints the resource manifest dsc discovers the resource by
    Manifest,
}

/// A DSC resource's operations on one instance. Each returns the state to
/// report, which `test` marks with whether it is the desired one.
pub trait Resource {
    type Instance: DeserializeOwned + Serialize;

    /// Why an operation failed, which the binary words for dsc.
    type Error;

    /// The instance's current state.
    ///
    /// # Errors
    ///
    /// When the state can't be read.
    fn get(&self, instance: &Self::Instance) -> Result<Self::Instance, Self::Error>;

    /// The instance's current state, and whether it is the desired one.
    ///
    /// # Errors
    ///
    /// When the state can't be read.
    fn test(&self, instance: &Self::Instance) -> Result<Self::Instance, Self::Error>;

    /// Puts the system in the instance's desired state, and reports the
    /// state that results.
    ///
    /// # Errors
    ///
    /// When the state can't be read or changed.
    fn set(&self, instance: &Self::Instance) -> Result<Self::Instance, Self::Error>;
}

/// Runs `resource` on the operation and instance dsc passed, printing the
/// state it reports. An error goes to stderr behind `name`, as
/// `render_error` words it.
pub fn run<R: Resource>(
    name: &'static str,
    resource: &R,
    render_error: fn(&R::Error) -> String,
) -> ExitCode {
    dispatch(name, resource, render_error, || {
        Err("has no generated manifest: its manifest is checked in beside its crate".to_owned())
    })
}

/// `run` for a resource that generates its manifest, which the `manifest`
/// subcommand prints for the binary `name` at `version`, the resource
/// crate's `CARGO_PKG_VERSION`.
pub fn run_with_manifest<R: Manifest>(
    name: &'static str,
    version: &'static str,
    resource: &R,
    render_error: fn(&R::Error) -> String,
) -> ExitCode {
    dispatch(name, resource, render_error, || {
        Ok(manifest::manifest::<R>(name, version))
    })
}

fn dispatch<R: Resource>(
    name: &'static str,
    resource: &R,
    render_error: fn(&R::Error) -> String,
    manifest: impl FnOnce() -> Result<serde_json::Value, String>,
) -> ExitCode {
    let matches = Args::command().name(name).get_matches();
    let operation = Args::from_arg_matches(&matches)
        .unwrap_or_else(|error| error.exit())
        .operation;
    let state = |reported: Result<R::Instance, R::Error>| {
        reported
            .map_err(|error| render_error(&error))
            .and_then(|state| {
                serde_json::to_string(&state)
                    .map_err(|error| format!("couldn't report the state: {error}"))
            })
    };
    let printed = match operation {
        Operation::Get { input } => {
            parse(&input).and_then(|instance| state(resource.get(&instance)))
        }
        Operation::Test { input } => {
            parse(&input).and_then(|instance| state(resource.test(&instance)))
        }
        Operation::Set { input } => {
            parse(&input).and_then(|instance| state(resource.set(&instance)))
        }
        Operation::Manifest => manifest().and_then(|manifest| {
            serde_json::to_string_pretty(&manifest)
                .map_err(|error| format!("couldn't print the manifest: {error}"))
        }),
    };
    match printed {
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

/// A resource's messages to dsc: JSON lines on stderr, which dsc relays at
/// their level while the resource runs. dsc labels a line only with the
/// process's ID, so each carries the resource's name.
pub struct Log {
    name: &'static str,
}

/// The levels a `Log` reports at, keyed as dsc reads them.
#[derive(Clone, Copy)]
enum Level {
    Info,
    Warn,
}

impl Level {
    const fn key(self) -> &'static str {
        match self {
            Level::Info => "info",
            Level::Warn => "warn",
        }
    }
}

impl Log {
    /// The log of the resource `name`, the same name `run` takes.
    #[must_use]
    pub const fn new(name: &'static str) -> Self {
        Self { name }
    }

    /// Reports `message` as progress, which dsc shows from its `info` trace
    /// level up.
    pub fn info(&self, message: &str) {
        eprintln!("{}", self.line(Level::Info, message));
    }

    /// Reports `message` as a warning, which dsc shows at its default trace
    /// level without failing the resource.
    pub fn warn(&self, message: &str) {
        eprintln!("{}", self.line(Level::Warn, message));
    }

    fn line(&self, level: Level, message: &str) -> String {
        serde_json::json!({ level.key(): format!("{}: {message}", self.name) }).to_string()
    }
}

fn parse<T: DeserializeOwned>(input: &str) -> Result<T, String> {
    serde_json::from_str(input).map_err(|error| format!("invalid instance: {error}"))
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

/// `error` and each error beneath it through `source`, joined by `: `, so
/// none is printed twice: a message words only its own part and leaves its
/// cause to its source.
///
/// `std::error::Report` prints the same line, but it is unstable.
#[must_use]
pub fn render_chain<E: std::error::Error>(error: &E) -> String {
    std::iter::successors(Some(error as &dyn std::error::Error), |error| {
        error.source()
    })
    .map(ToString::to_string)
    .collect::<Vec<_>>()
    .join(": ")
}

#[cfg(test)]
mod tests {
    use super::{Level, Log, render_chain};
    use serde_json::{Value, json};
    use std::io;

    #[derive(Debug, thiserror::Error)]
    #[error("couldn't read {name}")]
    struct Unreadable {
        name: &'static str,
        source: io::Error,
    }

    #[derive(Debug, thiserror::Error)]
    #[error("couldn't install vim")]
    struct Uninstallable {
        source: Unreadable,
    }

    #[test]
    fn renders_an_error_without_a_source_as_its_message() {
        assert_eq!(
            render_chain(&io::Error::other("access denied")),
            "access denied"
        );
    }

    #[test]
    fn renders_an_error_behind_its_source() {
        let error = Unreadable {
            name: "Path",
            source: io::Error::other("access denied"),
        };
        assert_eq!(render_chain(&error), "couldn't read Path: access denied");
    }

    #[test]
    fn renders_every_source_in_the_chain() {
        let error = Uninstallable {
            source: Unreadable {
                name: "Path",
                source: io::Error::other("access denied"),
            },
        };
        assert_eq!(
            render_chain(&error),
            "couldn't install vim: couldn't read Path: access denied"
        );
    }

    fn line(level: Level, message: &str) -> Value {
        serde_json::from_str(&Log::new("dsc-thing").line(level, message)).expect("JSON")
    }

    #[test]
    fn writes_progress_under_the_info_key_behind_the_resources_name() {
        assert_eq!(
            line(Level::Info, "running setup"),
            json!({ "info": "dsc-thing: running setup" })
        );
    }

    #[test]
    fn writes_a_warning_under_the_warn_key_behind_the_resources_name() {
        assert_eq!(
            line(Level::Warn, "restart needed"),
            json!({ "warn": "dsc-thing: restart needed" })
        );
    }
}
