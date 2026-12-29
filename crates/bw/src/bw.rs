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

#[cfg(test)]
mod tests {
    use super::{Cli, Program, Proof};
    use gtbuchanan_test_utils::Sandbox;

    const BW: &str = "bin/bw";

    /* A native bw stub that records its arguments, and the BW_SESSION and
     * BW_PASSWORD it was handed. */
    fn recording(sandbox: &Sandbox, path: std::path::PathBuf) -> Program {
        sandbox.record_env(BW, "BW_SESSION");
        sandbox.record_env(BW, "BW_PASSWORD");
        Program { path }
    }

    /// A bw that prints `answer` and exits 0.
    fn answering(sandbox: &Sandbox, answer: &str) -> Program {
        let path = sandbox.answering_stub(BW, answer);
        recording(sandbox, path)
    }

    /// A bw that prints nothing and exits `code`.
    fn failing(sandbox: &Sandbox, code: u8) -> Program {
        let path = sandbox.failing_stub(BW, code);
        recording(sandbox, path)
    }

    fn password() -> Proof {
        Proof::Password("hunter2".into())
    }

    #[test]
    fn unlocks_to_the_session_bw_prints() {
        let sandbox = Sandbox::new();
        let bw = answering(&sandbox, "KEY");
        assert_eq!(
            sandbox.spawning(|| bw.unlock(&password())),
            Ok("KEY".into())
        );
    }

    #[test]
    fn hands_bw_the_password_through_its_environment() {
        let sandbox = Sandbox::new();
        let bw = answering(&sandbox, "KEY");

        let _ = sandbox.spawning(|| bw.unlock(&password()));

        assert_eq!(
            (
                sandbox.recorded_args(BW),
                sandbox.recorded_env(BW, "BW_PASSWORD")
            ),
            (
                Some(vec![
                    "unlock".into(),
                    "--passwordenv".into(),
                    "BW_PASSWORD".into(),
                    "--raw".into()
                ]),
                Some("hunter2".into())
            )
        );
    }

    #[test]
    fn unlocks_through_the_desktop_app_without_a_password() {
        let sandbox = Sandbox::new();
        let bw = answering(&sandbox, "KEY");

        let _ = sandbox.spawning(|| bw.unlock(&Proof::Desktop));

        assert_eq!(
            (
                sandbox.recorded_args(BW),
                sandbox.recorded_env(BW, "BW_PASSWORD")
            ),
            (Some(vec!["unlock".into(), "--raw".into()]), None)
        );
    }

    #[test]
    fn fails_when_bw_does_not_unlock() {
        let sandbox = Sandbox::new();
        let bw = failing(&sandbox, 1);
        assert!(sandbox.spawning(|| bw.unlock(&password())).is_err());
    }

    #[test]
    fn fails_when_bw_unlocks_to_nothing() {
        let sandbox = Sandbox::new();
        let bw = answering(&sandbox, "");
        assert!(sandbox.spawning(|| bw.unlock(&password())).is_err());
    }

    #[test]
    fn fails_when_bw_cannot_run() {
        let sandbox = Sandbox::new();
        let bw = Program {
            path: sandbox.root().join("bin/absent"),
        };
        assert!(sandbox.spawning(|| bw.unlock(&password())).is_err());
    }

    #[test]
    fn checks_the_session_through_bws_environment() {
        let sandbox = Sandbox::new();
        let bw = answering(&sandbox, "");

        assert!(sandbox.spawning(|| bw.accepts("KEY")));
        assert_eq!(
            (
                sandbox.recorded_args(BW),
                sandbox.recorded_env(BW, "BW_SESSION")
            ),
            (
                Some(vec!["unlock".into(), "--check".into()]),
                Some("KEY".into())
            )
        );
    }

    #[test]
    fn rejects_a_session_the_vault_rejects() {
        let sandbox = Sandbox::new();
        let bw = failing(&sandbox, 1);
        assert!(!sandbox.spawning(|| bw.accepts("KEY")));
    }

    #[test]
    fn locks_the_vault() {
        let sandbox = Sandbox::new();
        let bw = answering(&sandbox, "");

        sandbox.spawning(|| bw.lock());

        assert_eq!(
            (
                sandbox.recorded_args(BW),
                sandbox.recorded_env(BW, "BW_SESSION")
            ),
            (Some(vec!["lock".into()]), None)
        );
    }

    #[test]
    fn reads_the_vaults_state() {
        let sandbox = Sandbox::new();
        let bw = answering(&sandbox, r#"{"status":"locked"}"#);
        assert_eq!(sandbox.spawning(|| bw.status()).as_deref(), Some("locked"));
    }

    #[test]
    fn reads_no_state_when_bw_reports_none() {
        let sandbox = Sandbox::new();
        let bw = answering(&sandbox, "");
        assert_eq!(sandbox.spawning(|| bw.status()), None);
    }
}
