//! The Bitwarden CLI this wrapper wraps, as far as the session cache uses it.

use crate::prompt::Proof;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// What the session cache asks of the Bitwarden CLI.
pub trait Cli {
    /// The session key `proof` unlocks.
    ///
    /// # Errors
    ///
    /// When bw can't run, or doesn't unlock.
    fn unlock(&self, proof: &Proof) -> Result<String, String>;

    /// Whether the vault accepts `key` as a session.
    fn accepts(&self, key: &str) -> bool;

    /// Locks the vault, ignoring whether it was unlocked.
    fn lock(&self);

    /// The vault's state as bw reports it, such as `locked`, or `None` when
    /// it reports none.
    fn status(&self) -> Option<String>;
}

/// The real bw, not this wrapper.
pub struct Program {
    pub path: PathBuf,
}

impl Program {
    /* Nothing reaches bw's stdin, and its output is dropped unless a caller
     * asks for it. */
    fn run(&self, args: &[&str]) -> Command {
        let mut command = Command::new(&self.path);
        command
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        command
    }
}

impl Cli for Program {
    /* A password reaches bw through its environment alone; on the command
     * line it would show in any process listing. With none, bw asks the
     * desktop app, which raises its own prompt. bw's own diagnostics, such
     * as a wrong password, keep the caller's stderr. */
    fn unlock(&self, proof: &Proof) -> Result<String, String> {
        let mut unlock = match proof {
            Proof::Password(password) => {
                let mut command = self.run(&["unlock", "--passwordenv", "BW_PASSWORD", "--raw"]);
                command.env("BW_PASSWORD", password);
                command
            }
            Proof::Desktop => self.run(&["unlock", "--raw"]),
        };
        let output = unlock
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .output()
            .map_err(|error| format!("could not run bw: {error}"))?;
        output
            .status
            .success()
            .then(|| String::from_utf8(output.stdout).ok())
            .flatten()
            .map(|key| key.trim_end().to_owned())
            .filter(|key| !key.is_empty())
            .ok_or_else(|| "unlock failed".into())
    }

    fn accepts(&self, key: &str) -> bool {
        self.run(&["unlock", "--check"])
            .env("BW_SESSION", key)
            .status()
            .is_ok_and(|status| status.success())
    }

    fn lock(&self) {
        let _ = self.run(&["lock"]).status();
    }

    fn status(&self) -> Option<String> {
        #[derive(serde::Deserialize)]
        struct Status {
            status: String,
        }
        let output = self.run(&["status"]).stdout(Stdio::piped()).output().ok()?;
        serde_json::from_slice::<Status>(&output.stdout)
            .ok()
            .map(|status| status.status)
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::{Cli, Program, Proof};
    use dotfiles_test_utils::Sandbox;

    /* A bw stub that records each call as `args|BW_SESSION|BW_PASSWORD`.
     * `unlock --raw` prints `unlocked` and exits `unlock_exit`; `unlock
     * --check` exits `check_exit`; `status` prints `status`. The sandbox's
     * path is written in, since bw runs outside its environment. */
    struct Stub<'s> {
        unlocked: &'s str,
        unlock_exit: u8,
        check_exit: u8,
        status: &'s str,
    }

    const STUB: Stub = Stub {
        unlocked: "KEY",
        unlock_exit: 0,
        check_exit: 0,
        status: r#"{"status":"locked"}"#,
    };

    fn program(sandbox: &Sandbox, stub: &Stub) -> Program {
        let root = sandbox.root().display();
        sandbox.stub(
            "bin/bw",
            &format!(
                r#"printf '%s|%s|%s\n' "$*" "${{BW_SESSION-<unset>}}" "${{BW_PASSWORD-<unset>}}" >>'{root}/bw.calls'
case "$*" in
"unlock --check") exit {check} ;;
unlock*) printf '%s' '{unlocked}'; exit {unlock} ;;
status) printf '%s' '{status}' ;;
esac
"#,
                check = stub.check_exit,
                unlocked = stub.unlocked,
                unlock = stub.unlock_exit,
                status = stub.status,
            ),
        );
        Program {
            path: sandbox.root().join("bin/bw"),
        }
    }

    fn calls(sandbox: &Sandbox) -> Vec<String> {
        sandbox
            .read("bw.calls")
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    #[test]
    fn unlocks_to_the_session_bw_prints() {
        let sandbox = Sandbox::new();
        let bw = program(&sandbox, &STUB);
        assert_eq!(
            sandbox.spawning(|| bw.unlock(&Proof::Password("hunter2".into()))),
            Ok("KEY".into())
        );
    }

    #[test]
    fn hands_bw_the_password_through_its_environment() {
        let sandbox = Sandbox::new();
        let bw = program(&sandbox, &STUB);

        let _ = sandbox.spawning(|| bw.unlock(&Proof::Password("hunter2".into())));

        assert_eq!(
            calls(&sandbox),
            ["unlock --passwordenv BW_PASSWORD --raw|<unset>|hunter2"]
        );
    }

    #[test]
    fn fails_when_bw_does_not_unlock() {
        let sandbox = Sandbox::new();
        let bw = program(
            &sandbox,
            &Stub {
                unlock_exit: 1,
                ..STUB
            },
        );
        assert!(
            sandbox
                .spawning(|| bw.unlock(&Proof::Password("hunter2".into())))
                .is_err()
        );
    }

    #[test]
    fn fails_when_bw_unlocks_to_nothing() {
        let sandbox = Sandbox::new();
        let bw = program(
            &sandbox,
            &Stub {
                unlocked: "",
                ..STUB
            },
        );
        assert!(
            sandbox
                .spawning(|| bw.unlock(&Proof::Password("hunter2".into())))
                .is_err()
        );
    }

    #[test]
    fn fails_when_bw_cannot_run() {
        let sandbox = Sandbox::new();
        let bw = Program {
            path: sandbox.root().join("bin/absent"),
        };
        assert!(
            sandbox
                .spawning(|| bw.unlock(&Proof::Password("hunter2".into())))
                .is_err()
        );
    }

    #[test]
    fn checks_the_session_through_bws_environment() {
        let sandbox = Sandbox::new();
        let bw = program(&sandbox, &STUB);

        assert!(sandbox.spawning(|| bw.accepts("KEY")));
        assert_eq!(calls(&sandbox), ["unlock --check|KEY|<unset>"]);
    }

    #[test]
    fn rejects_a_session_the_vault_rejects() {
        let sandbox = Sandbox::new();
        let bw = program(
            &sandbox,
            &Stub {
                check_exit: 1,
                ..STUB
            },
        );
        assert!(!sandbox.spawning(|| bw.accepts("KEY")));
    }

    #[test]
    fn locks_the_vault() {
        let sandbox = Sandbox::new();
        let bw = program(&sandbox, &STUB);

        sandbox.spawning(|| bw.lock());

        assert_eq!(calls(&sandbox), ["lock|<unset>|<unset>"]);
    }

    #[test]
    fn reads_the_vaults_state() {
        let sandbox = Sandbox::new();
        let bw = program(&sandbox, &STUB);
        assert_eq!(sandbox.spawning(|| bw.status()).as_deref(), Some("locked"));
    }

    #[test]
    fn reads_no_state_when_bw_reports_none() {
        let sandbox = Sandbox::new();
        let bw = program(&sandbox, &Stub { status: "", ..STUB });
        assert_eq!(sandbox.spawning(|| bw.status()), None);
    }
}
