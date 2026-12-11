//! What a `bw` command line asks of the wrapper.

use std::ffi::OsString;

/// What the wrapper does with a command line.
#[derive(Debug, PartialEq, Eq)]
pub enum Invocation {
    /// One of the wrapper's own `bw session` subcommands.
    Session(SessionCommand),
    /// `bw session` with no subcommand or an unknown one.
    SessionUsage,
    /// Runs bw as it is: the subcommand never decrypts the vault, or the
    /// caller already holds a session.
    Passthrough,
    /// Runs bw with the cached session in its environment.
    WithSession,
}

#[derive(Debug, PartialEq, Eq)]
pub enum SessionCommand {
    Key,
    Check,
    Status,
    Lock,
    Reset,
}

/* The subcommands that never decrypt the vault. Everything else gets the
 * session, so a subcommand added upstream works rather than failing locked. */
const SESSION_FREE: &[&str] = &[
    "completion",
    "config",
    "encode",
    "generate",
    "help",
    "lock",
    "login",
    "logout",
    "status",
    "unlock",
    "update",
];

/// What `args`, the program name excluded, asks for. `has_session` says the
/// caller's environment already carries a session.
#[must_use]
pub fn parse(args: &[OsString], has_session: bool) -> Invocation {
    let words: Vec<&str> = args
        .iter()
        .map(|arg| arg.to_str().unwrap_or_default())
        .collect();
    if words.first() == Some(&"session") {
        return words
            .get(1)
            .and_then(|name| session_command(name))
            .map_or(Invocation::SessionUsage, Invocation::Session);
    }
    let carries_session = has_session
        || words
            .iter()
            .any(|word| *word == "--session" || word.starts_with("--session="));
    /* No subcommand at all means help or version flags. */
    let subcommand = words.iter().find(|word| !word.starts_with('-'));
    match subcommand {
        Some(name) if !carries_session && !SESSION_FREE.contains(name) => Invocation::WithSession,
        _ => Invocation::Passthrough,
    }
}

fn session_command(name: &str) -> Option<SessionCommand> {
    match name {
        "key" => Some(SessionCommand::Key),
        "check" => Some(SessionCommand::Check),
        "status" => Some(SessionCommand::Status),
        "lock" => Some(SessionCommand::Lock),
        "reset" => Some(SessionCommand::Reset),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{Invocation, SessionCommand, parse};
    use std::ffi::OsString;

    fn args(line: &[&str]) -> Vec<OsString> {
        line.iter().map(OsString::from).collect()
    }

    fn classify(line: &[&str]) -> Invocation {
        parse(&args(line), false)
    }

    #[test]
    fn wants_the_session_for_get() {
        assert_eq!(classify(&["get", "item", "x"]), Invocation::WithSession);
    }

    #[test]
    fn wants_the_session_for_list() {
        assert_eq!(classify(&["list", "items"]), Invocation::WithSession);
    }

    #[test]
    fn wants_the_session_for_a_subcommand_it_does_not_know() {
        /* A subcommand added upstream works, rather than failing locked. */
        assert_eq!(classify(&["receive", "url"]), Invocation::WithSession);
    }

    #[test]
    fn finds_the_subcommand_after_global_flags() {
        assert_eq!(
            classify(&["--pretty", "--nointeraction", "get", "item", "x"]),
            Invocation::WithSession
        );
    }

    #[test]
    fn leaves_status_without_a_session() {
        assert_eq!(classify(&["status"]), Invocation::Passthrough);
    }

    #[test]
    fn leaves_every_subcommand_that_never_decrypts_without_a_session() {
        for subcommand in [
            "completion",
            "config",
            "encode",
            "generate",
            "help",
            "lock",
            "login",
            "logout",
            "status",
            "unlock",
            "update",
        ] {
            assert_eq!(
                classify(&[subcommand]),
                Invocation::Passthrough,
                "{subcommand}"
            );
        }
    }

    #[test]
    fn leaves_flags_alone_without_a_session() {
        assert_eq!(classify(&["--version"]), Invocation::Passthrough);
    }

    #[test]
    fn leaves_no_arguments_without_a_session() {
        assert_eq!(classify(&[]), Invocation::Passthrough);
    }

    #[test]
    fn keeps_a_session_the_caller_supplied() {
        assert_eq!(
            parse(&args(&["get", "item", "x"]), true),
            Invocation::Passthrough
        );
    }

    #[test]
    fn keeps_a_session_passed_as_a_flag() {
        assert_eq!(
            classify(&["get", "item", "x", "--session", "CALLER"]),
            Invocation::Passthrough
        );
    }

    #[test]
    fn keeps_a_session_passed_as_a_flag_with_its_value_attached() {
        assert_eq!(
            classify(&["get", "item", "x", "--session=CALLER"]),
            Invocation::Passthrough
        );
    }

    #[test]
    fn reads_each_session_subcommand() {
        for (name, command) in [
            ("key", SessionCommand::Key),
            ("check", SessionCommand::Check),
            ("status", SessionCommand::Status),
            ("lock", SessionCommand::Lock),
            ("reset", SessionCommand::Reset),
        ] {
            assert_eq!(classify(&["session", name]), Invocation::Session(command));
        }
    }

    #[test]
    fn has_no_default_session_subcommand() {
        /* With no subcommand, printing the key would put it on a terminal by
         * accident. */
        assert_eq!(classify(&["session"]), Invocation::SessionUsage);
    }

    #[test]
    fn refuses_an_unknown_session_subcommand() {
        assert_eq!(
            classify(&["session", "frobnicate"]),
            Invocation::SessionUsage
        );
    }

    #[test]
    fn manages_the_cache_even_when_the_caller_holds_a_session() {
        assert_eq!(
            parse(&args(&["session", "lock"]), true),
            Invocation::Session(SessionCommand::Lock)
        );
    }
}
