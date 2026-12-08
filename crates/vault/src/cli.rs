//! Reading `vault`'s arguments.

use crate::instance::Instance;
use crate::profile::{self, Profile};

pub const USAGE: &str = "usage: vault <profile> check|status|refresh|reset [--instance <id>]";

/// The message for a bad invocation: what's wrong, then how to call it.
#[must_use]
pub fn usage(problem: &str) -> String {
    format!(
        "vault: {problem}\n{USAGE}\nprofiles: {}\n",
        profile::NAMES.join(", ")
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Check,
    Status,
    Refresh,
    Reset,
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
/// What's wrong with the invocation, for the usage message.
pub fn parse(args: &[String], var: &dyn Fn(&str) -> Option<String>) -> Result<Invocation, String> {
    let mut positional = Vec::new();
    let mut instance_flag = None;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        if let Some(value) = arg.strip_prefix("--instance=") {
            instance_flag = Some(value.to_owned());
        } else if arg == "--instance" {
            instance_flag = Some(rest.next().ok_or("--instance needs a value")?.clone());
        } else {
            positional.push(arg.as_str());
        }
    }
    let [name, command] = positional[..] else {
        return Err("expected a profile and a command".into());
    };
    let query = profile::query_env(name).and_then(var);
    let profile = profile::named(name, query).ok_or_else(|| format!("unknown profile: {name}"))?;
    let command = match command {
        "check" => Command::Check,
        "status" => Command::Status,
        "refresh" => Command::Refresh,
        "reset" => Command::Reset,
        _ => return Err(format!("unknown command: {command}")),
    };
    Ok(Invocation {
        profile,
        command,
        instance_flag,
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
    fn usage_says_what_is_wrong_and_names_the_profiles() {
        assert_eq!(
            super::usage("unknown profile: ssh"),
            "vault: unknown profile: ssh\n\
             usage: vault <profile> check|status|refresh|reset [--instance <id>]\n\
             profiles: grafana, hass\n"
        );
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
