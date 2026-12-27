//! The command-line contract every command-based DSC resource shares: dsc
//! runs it as `get`, `test` or `set` with the instance as JSON in `--input`,
//! and reads the state it reports back as JSON on stdout. Nothing here knows
//! what a resource manages: each resource crate implements `Resource` and
//! hands it to `run`.

use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use serde::{Serialize, de::DeserializeOwned};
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
    let matches = Args::command().name(name).get_matches();
    let operation = Args::from_arg_matches(&matches)
        .unwrap_or_else(|error| error.exit())
        .operation;
    let reported = match operation {
        Operation::Get { input } => parse(&input).and_then(|instance| {
            resource
                .get(&instance)
                .map_err(|error| render_error(&error))
        }),
        Operation::Test { input } => parse(&input).and_then(|instance| {
            resource
                .test(&instance)
                .map_err(|error| render_error(&error))
        }),
        Operation::Set { input } => parse(&input).and_then(|instance| {
            resource
                .set(&instance)
                .map_err(|error| render_error(&error))
        }),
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

#[cfg(test)]
mod tests {
    use super::{Level, Log};
    use serde_json::{Value, json};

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
