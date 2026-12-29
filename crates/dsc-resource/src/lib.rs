//! The command-line contract every command-based DSC resource shares: dsc
//! runs it as `get`, `test` or `set` with the instance as JSON in `--input`,
//! and reads the state it reports back as JSON on stdout. Nothing here knows
//! what a resource manages: each resource crate implements `Resource` and
//! hands it to `run!`.

use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use schemars::JsonSchema;
use serde::{Serialize, de::DeserializeOwned};
use std::process::ExitCode;

pub mod manifest;

pub use properties::Exist;
use properties::InDesiredState;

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

/// What `test` reports: the instance's current state, and whether it is the
/// desired one, which `run` prints as `_inDesiredState` after the state's
/// properties.
#[derive(Debug, Serialize)]
pub struct Tested<I> {
    /// The instance's current state, as `get` would report it.
    #[serde(flatten)]
    pub state: I,
    /// Whether `state` is the desired one.
    #[serde(rename = "_inDesiredState")]
    pub in_desired_state: bool,
}

/// A DSC resource: what its manifest states about it, and its operations on
/// one instance. Each operation returns the state to report, which `test`
/// marks with whether it is the desired one.
pub trait Resource {
    /// One instance, as dsc passes it and as the resource reports it back.
    /// Its schema is the one the manifest embeds.
    type Instance: DeserializeOwned + Serialize + JsonSchema;

    /// Why an operation failed, which the binary words for dsc.
    type Error;

    /// The resource's fully qualified type name, such as `Dotfiles/Symlink`.
    const TYPE: &'static str;

    /// What the resource manages, as `dsc resource list` shows it.
    const DESCRIPTION: &'static str;

    /// Whether `set` removes an instance whose `_exist` is false, rather than
    /// leaving dsc to call a `delete` the resource doesn't have.
    const HANDLES_EXIST: bool;

    /// Whether `set` tests the instance itself and changes nothing already in
    /// its desired state, so dsc needn't run `test` first.
    const IMPLEMENTS_PRETEST: bool;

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
    fn test(&self, instance: &Self::Instance) -> Result<Tested<Self::Instance>, Self::Error>;

    /// Puts the system in the instance's desired state, and reports the
    /// state that results.
    ///
    /// # Errors
    ///
    /// When the state can't be read or changed.
    fn set(&self, instance: &Self::Instance) -> Result<Self::Instance, Self::Error>;
}

/// Runs `resource` on the operation and instance dsc passed, printing the
/// state it reports, or for `manifest`, the resource manifest of the binary
/// `name` at `version`, the resource crate's `CARGO_PKG_VERSION`. An error
/// goes to stderr behind `name`, as `render_error` words it.
pub fn run<R: Resource>(
    name: &'static str,
    version: &'static str,
    resource: &R,
    render_error: fn(&R::Error) -> String,
) -> ExitCode {
    let matches = Args::command().name(name).get_matches();
    let operation = Args::from_arg_matches(&matches)
        .unwrap_or_else(|error| error.exit())
        .operation;
    let report = |printed: serde_json::Result<String>| {
        printed.map_err(|error| format!("couldn't report the state: {error}"))
    };
    let state = |reported: Result<R::Instance, R::Error>| {
        reported
            .map_err(|error| render_error(&error))
            .and_then(|state| report(serde_json::to_string(&state)))
    };
    let printed = match operation {
        Operation::Get { input } => {
            parse(&input).and_then(|instance| state(resource.get(&instance)))
        }
        Operation::Test { input } => parse(&input).and_then(|instance| {
            resource
                .test(&instance)
                .map_err(|error| render_error(&error))
                .and_then(|tested| report(serde_json::to_string(&tested)))
        }),
        Operation::Set { input } => {
            parse(&input).and_then(|instance| state(resource.set(&instance)))
        }
        Operation::Manifest => {
            serde_json::to_string_pretty(&manifest::manifest::<R>(name, version))
                .map_err(|error| format!("couldn't print the manifest: {error}"))
        }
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

/// Calls [`run`] with the name of the binary it expands in and its crate's
/// version, as Cargo sets them, so a resource never types either one.
///
/// # Remarks
///
/// It takes a list of resources so that a binary hosting several types keeps
/// the same call. Only one is supported yet; a second fails to compile.
///
/// # Example
///
/// The example is not compiled: Cargo sets `CARGO_BIN_NAME` only for a binary
/// target.
///
/// ```ignore
/// fn main() -> ExitCode {
///     dotfiles_dsc_resource::run!(dotfiles_dsc_resource::render_chain; &Font::new(Live))
/// }
/// ```
#[macro_export]
macro_rules! run {
    ($render_error:expr; $resource:expr $(,)?) => {
        $crate::run(
            env!("CARGO_BIN_NAME"),
            env!("CARGO_PKG_VERSION"),
            $resource,
            $render_error,
        )
    };
    ($render_error:expr; $($resource:expr),+ $(,)?) => {
        compile_error!("run! supports one resource per binary yet")
    };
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

/// The instance in `input`, without the `_inDesiredState` a reported state
/// passed back as input carries: the schema declares it, and no instance
/// type does.
fn parse<T: DeserializeOwned>(input: &str) -> Result<T, String> {
    let invalid = |error: serde_json::Error| format!("invalid instance: {error}");
    let mut instance: serde_json::Value = serde_json::from_str(input).map_err(invalid)?;
    if let Some(properties) = instance.as_object_mut() {
        properties.remove("_inDesiredState");
    }
    serde_json::from_value(instance).map_err(invalid)
}

/// A serde `default` of true, for a property an instance turns off by
/// passing false:
/// `#[serde(default = "dotfiles_dsc_resource::default_true")]`.
#[must_use]
pub const fn default_true() -> bool {
    true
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
    use super::{Level, Log, Tested, parse, render_chain};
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

    #[derive(serde::Serialize)]
    struct Package {
        name: &'static str,
        arch: &'static str,
    }

    #[test]
    fn reports_a_tested_state_with_in_desired_state_after_its_properties() {
        let tested = Tested {
            state: Package {
                name: "vim",
                arch: "arm64",
            },
            in_desired_state: false,
        };
        assert_eq!(
            serde_json::to_string(&tested).ok().as_deref(),
            Some(r#"{"name":"vim","arch":"arm64","_inDesiredState":false}"#)
        );
    }

    #[derive(Debug, PartialEq, serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Named {
        name: String,
    }

    #[test]
    fn parses_an_instance_that_passes_back_in_desired_state() {
        assert_eq!(
            parse::<Named>(r#"{"name":"vim","_inDesiredState":false}"#),
            Ok(Named {
                name: "vim".to_owned()
            })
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
