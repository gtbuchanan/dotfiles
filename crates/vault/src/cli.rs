//! Reading `vault`'s arguments.

use crate::instance::Instance;
use crate::profile::{self, Profile};
use clap::builder::PossibleValuesParser;
use clap::error::ErrorKind;
use clap::{CommandFactory, Parser, ValueEnum};

/// Diagnoses the credential a profile resolves from the vault, without
/// printing it.
#[derive(Parser)]
#[command(name = "vault")]
struct Args {
    /// The credential to diagnose
    #[arg(value_parser = PossibleValuesParser::new(profile::NAMES))]
    profile: String,
    command: Command,
    /// The instance to act on, for a profile with several
    #[arg(long, value_name = "ID")]
    instance: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Command {
    /// Resolves the credential and reports its shape
    Check,
    /// Reports which caches are valid, from their expiries alone
    Status,
    /// Drops the caches, then resolves the credential from the vault
    Refresh,
    /// Removes every cache and the hardware key
    Reset,
}

/// `problem` as an invocation error, with the usage after it.
#[must_use]
pub fn error(problem: &str) -> clap::Error {
    Args::command().error(ErrorKind::ValueValidation, problem)
}

#[derive(Debug)]
pub struct Invocation {
    pub profile: Profile,
    pub command: Command,
    /// The `--instance` value, chosen into an [`Instance`] only by the
    /// commands that act on one.
    pub instance_flag: Option<String>,
}

impl Invocation {
    /// The instance this run means.
    ///
    /// # Errors
    ///
    /// As [`Instance::chosen`].
    pub fn instance(&self, var: &dyn Fn(&str) -> Option<String>) -> Result<Instance, String> {
        Instance::chosen(&self.profile, self.instance_flag.clone(), var)
    }
}

/// What `args`, the program name excluded, ask for.
///
/// # Errors
///
/// What's wrong with the invocation, or the help it asked for.
pub fn parse(
    args: &[String],
    var: &dyn Fn(&str) -> Option<String>,
) -> Result<Invocation, clap::Error> {
    let args =
        Args::try_parse_from(std::iter::once("vault").chain(args.iter().map(String::as_str)))?;
    let query = profile::query_env(&args.profile).and_then(var);
    let profile = profile::named(&args.profile, query)
        .ok_or_else(|| error(&format!("unknown profile: {}", args.profile)))?;
    Ok(Invocation {
        profile,
        command: args.command,
        instance_flag: args.instance,
    })
}

#[cfg(test)]
mod tests {
    use super::{Command, parse};

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    fn none(_: &str) -> Option<String> {
        None
    }

    #[test]
    fn names_the_profiles_when_refusing_one() {
        let error = parse(&args(&["ssh", "check"]), &none)
            .unwrap_err()
            .to_string();
        assert!(error.contains("grafana, hass"), "{error}");
    }

    #[test]
    fn reads_a_profile_and_a_command() {
        let invocation = parse(&args(&["hass", "check"]), &none).unwrap();
        assert_eq!(
            (invocation.profile.name, invocation.command),
            ("hass", Command::Check)
        );
    }

    #[test]
    fn reads_every_command() {
        for (name, command) in [
            ("check", Command::Check),
            ("status", Command::Status),
            ("refresh", Command::Refresh),
            ("reset", Command::Reset),
        ] {
            assert_eq!(
                parse(&args(&["hass", name]), &none).unwrap().command,
                command
            );
        }
    }

    #[test]
    fn reads_the_instance_flag_in_either_form() {
        for form in [
            &["hass", "check", "--instance", "x"][..],
            &["hass", "--instance=x", "check"],
        ] {
            assert_eq!(
                parse(&args(form), &none).unwrap().instance_flag.as_deref(),
                Some("x"),
                "{form:?}"
            );
        }
    }

    #[test]
    fn refuses_an_instance_flag_without_a_value() {
        assert!(parse(&args(&["hass", "check", "--instance"]), &none).is_err());
    }

    #[test]
    fn refuses_a_missing_command() {
        assert!(parse(&args(&["hass"]), &none).is_err());
    }

    #[test]
    fn refuses_an_unknown_profile() {
        assert!(parse(&args(&["ssh", "check"]), &none).is_err());
    }

    #[test]
    fn refuses_an_unknown_command() {
        assert!(parse(&args(&["hass", "credential"]), &none).is_err());
    }

    #[test]
    fn searches_for_the_profiles_overridden_item() {
        let var = |name: &str| (name == "HASS_VAULT_ITEM").then(|| "Other".to_owned());
        assert_eq!(
            parse(&args(&["hass", "check"]), &var)
                .unwrap()
                .profile
                .query,
            "Other"
        );
    }
}
