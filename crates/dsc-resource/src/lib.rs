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
