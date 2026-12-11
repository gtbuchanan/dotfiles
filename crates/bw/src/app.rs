//! The `bw` wrapper, with its session passed in, so `main` holds only the
//! wiring and the exec.

use crate::invocation::{self, Invocation, SessionCommand};
use crate::session::Session;
use std::ffi::OsString;
use std::io::Write;

/// What `main` does once a run is decided.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Exits with this code.
    Exit(i32),
    /// Replaces this process with bw, with this session in its environment
    /// when there is one.
    Exec(Option<String>),
}

/// Runs the wrapper with `args`, the program name excluded. `has_session`
/// says the caller's environment already carries a session. A failure exits
/// 1, and a bad `bw session` invocation 2.
pub fn run(
    args: &[OsString],
    has_session: bool,
    session: &Session,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Outcome {
    match invocation::parse(args, has_session) {
        Invocation::Passthrough => Outcome::Exec(None),
        Invocation::WithSession => match session.key(err) {
            Ok(key) => Outcome::Exec(Some(key)),
            Err(problem) => {
                let _ = writeln!(err, "bw: {problem}");
                let _ = writeln!(
                    err,
                    "bw: could not unlock the vault; run 'bw session check'"
                );
                Outcome::Exit(1)
            }
        },
        Invocation::Session(command) => Outcome::Exit(manage(&command, session, out, err)),
        Invocation::SessionUsage => {
            let _ = writeln!(err, "usage: bw session key|check|status|lock|reset");
            Outcome::Exit(2)
        }
    }
}

fn manage(
    command: &SessionCommand,
    session: &Session,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let reported = match command {
        SessionCommand::Key => session.key(err),
        SessionCommand::Check => session.check(err).map(|()| "session valid\n".to_owned()),
        SessionCommand::Status => Ok(session.status()),
        SessionCommand::Lock => {
            session.lock();
            Ok("vault locked\n".to_owned())
        }
        SessionCommand::Reset => session
            .reset()
            .map(|()| "vault locked\nhardware key removed\n".to_owned()),
    };
    match reported {
        Ok(text) => {
            let _ = out.write_all(text.as_bytes());
            0
        }
        Err(problem) => {
            let _ = writeln!(err, "bw: {problem}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Outcome, run};
    use crate::fake::{FakeBw, FakePrompts, FakeStore, NOW, bw, prompts, session, store};
    use dotfiles_test_utils::Sandbox;
    use std::ffi::OsString;

    struct Run {
        outcome: Outcome,
        out: String,
        err: String,
    }

    /* The fakes a run reaches, each replaceable by a test. */
    struct World {
        sandbox: Sandbox,
        store: FakeStore,
        prompts: FakePrompts,
        bw: FakeBw,
    }

    fn world() -> World {
        World {
            sandbox: Sandbox::new(),
            store: store(Some([1; 32])),
            prompts: prompts(),
            bw: bw(),
        }
    }

    fn cancelled() -> FakePrompts {
        FakePrompts {
            password: Ok(None),
            ..prompts()
        }
    }

    fn wrap_holding(world: &World, has_session: bool, line: &[&str]) -> Run {
        let args: Vec<OsString> = line.iter().map(OsString::from).collect();
        let session = session(&world.sandbox, &world.store, &world.prompts, &world.bw, NOW);
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let outcome = run(&args, has_session, &session, &mut out, &mut err);
        Run {
            outcome,
            out: String::from_utf8(out).unwrap(),
            err: String::from_utf8(err).unwrap(),
        }
    }

    fn wrap(world: &World, line: &[&str]) -> Run {
        wrap_holding(world, false, line)
    }

    #[test]
    fn hands_bw_the_session_for_a_subcommand_that_needs_it() {
        let run = wrap(&world(), &["get", "item", "x"]);
        assert_eq!(run.outcome, Outcome::Exec(Some("KEY".into())));
    }

    #[test]
    fn hands_bw_no_session_for_a_subcommand_that_needs_none() {
        let run = wrap(&world(), &["status"]);
        assert_eq!(run.outcome, Outcome::Exec(None));
    }

    #[test]
    fn does_not_unlock_for_a_subcommand_that_needs_no_session() {
        let world = world();
        let _ = wrap(&world, &["status"]);
        assert_eq!(world.bw.unlocks(), 0);
    }

    #[test]
    fn does_not_unlock_for_a_session_the_caller_holds() {
        let world = world();

        let run = wrap_holding(&world, true, &["get", "item"]);

        assert_eq!((run.outcome, world.bw.unlocks()), (Outcome::Exec(None), 0));
    }

    #[test]
    fn fails_without_running_bw_when_the_vault_does_not_unlock() {
        let world = World {
            prompts: cancelled(),
            ..world()
        };
        let run = wrap(&world, &["get", "item", "x"]);
        assert_eq!(run.outcome, Outcome::Exit(1));
    }

    #[test]
    fn points_at_the_check_when_the_vault_does_not_unlock() {
        let world = World {
            prompts: cancelled(),
            ..world()
        };
        let run = wrap(&world, &["get", "item", "x"]);
        assert!(run.err.contains("run 'bw session check'"), "{}", run.err);
    }

    #[test]
    fn prints_the_session_key_alone() {
        /* No newline: a caller captures it whole, as `bw unlock --raw`
         * prints it. */
        let run = wrap(&world(), &["session", "key"]);
        assert_eq!((run.outcome, run.out.as_str()), (Outcome::Exit(0), "KEY"));
    }

    #[test]
    fn fails_the_key_when_the_vault_does_not_unlock() {
        let world = World {
            prompts: cancelled(),
            ..world()
        };
        let run = wrap(&world, &["session", "key"]);
        assert_eq!((run.outcome, run.out.as_str()), (Outcome::Exit(1), ""));
    }

    #[test]
    fn reports_a_session_the_vault_accepts() {
        let run = wrap(&world(), &["session", "check"]);
        assert_eq!(
            (run.outcome, run.out.as_str()),
            (Outcome::Exit(0), "session valid\n")
        );
    }

    #[test]
    fn fails_the_check_when_the_vault_rejects_the_session() {
        let world = World {
            bw: FakeBw {
                accepts: false,
                ..bw()
            },
            ..world()
        };
        let run = wrap(&world, &["session", "check"]);
        assert_eq!(run.outcome, Outcome::Exit(1));
    }

    #[test]
    fn reports_the_status() {
        let run = wrap(&world(), &["session", "status"]);
        assert_eq!(
            (run.outcome, run.out.as_str()),
            (
                Outcome::Exit(0),
                "vault:     locked\nkey alias: present\ncache:     empty\n"
            )
        );
    }

    #[test]
    fn reports_the_lock() {
        let run = wrap(&world(), &["session", "lock"]);
        assert_eq!(
            (run.outcome, run.out.as_str()),
            (Outcome::Exit(0), "vault locked\n")
        );
    }

    #[test]
    fn reports_the_reset() {
        let run = wrap(&world(), &["session", "reset"]);
        assert_eq!(
            (run.outcome, run.out.as_str()),
            (Outcome::Exit(0), "vault locked\nhardware key removed\n")
        );
    }

    #[test]
    fn fails_the_reset_when_the_key_cannot_be_deleted() {
        let world = World {
            store: FakeStore {
                deletable: false,
                ..store(Some([1; 32]))
            },
            ..world()
        };
        let run = wrap(&world, &["session", "reset"]);
        assert_eq!(run.outcome, Outcome::Exit(1));
    }

    #[test]
    fn refuses_a_session_command_without_a_subcommand() {
        let run = wrap(&world(), &["session"]);
        assert_eq!((run.outcome, run.out.as_str()), (Outcome::Exit(2), ""));
    }

    #[test]
    fn prints_the_usage_for_a_session_command_without_a_subcommand() {
        let run = wrap(&world(), &["session"]);
        assert_eq!(run.err, "usage: bw session key|check|status|lock|reset\n");
    }
}
