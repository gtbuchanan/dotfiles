//! What the session cache asks of the user. On Termux, native Android
//! dialogs: a fingerprint before a cached session is used, and the master
//! password when there is none. On Windows, nothing of its own: the
//! Bitwarden desktop app raises Windows Hello when bw unlocks.
//!
//! Native dialogs rather than terminal input, as `pinentry-termux` and
//! `ssh-askpass` use: they reach the user when stdin is a pipe, as it
//! is when git drives ssh, and autofill can target a real field.

use dotfiles_termux::dialog;
use std::path::PathBuf;
use std::process::Command;

/// How the user proves to bw that they may unlock the vault.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Proof {
    /// The master password, which bw reads from its environment.
    Password(String),
    /// The Bitwarden desktop app's own prompt, which bw raises itself.
    Desktop,
}

/// What the session cache asks of the user.
pub trait Prompts {
    /// Succeeds once the user touches the sensor.
    ///
    /// # Errors
    ///
    /// When authentication fails or can't be asked for.
    fn fingerprint(&self) -> Result<(), String>;

    /// How the user will unlock the vault, or `None` when they cancelled.
    ///
    /// # Errors
    ///
    /// When the dialog can't be raised.
    fn proof(&self) -> Result<Option<Proof>, String>;
}

/// Whether a cached session needs a fingerprint before it's used.
pub enum Fingerprint {
    /// Through `termux-fingerprint` at this path.
    Required(PathBuf),
    /// For a device with no enrolled fingerprint.
    Skipped,
}

/// The dialogs, through Termux:API.
pub struct Termux {
    pub fingerprint: Fingerprint,
    /// `termux-dialog`.
    pub dialog: PathBuf,
}

impl Prompts for Termux {
    /* Fails closed: anything but the success result, including a sensor that
     * can't be asked, refuses the cached session. */
    fn fingerprint(&self) -> Result<(), String> {
        #[derive(serde::Deserialize)]
        struct Answer {
            auth_result: String,
        }
        let Fingerprint::Required(program) = &self.fingerprint else {
            return Ok(());
        };
        let output = dialog::output(Command::new(program).args([
            "-t",
            "Bitwarden",
            "-d",
            "Authenticate to use the cached vault session",
        ]))
        .map_err(|_| "could not ask for a fingerprint (pkg install termux-api)")?;
        serde_json::from_slice::<Answer>(&output)
            .ok()
            .filter(|answer| answer.auth_result == "AUTH_RESULT_SUCCESS")
            .map(|_| ())
            .ok_or_else(|| "fingerprint authentication failed".into())
    }

    fn proof(&self) -> Result<Option<Proof>, String> {
        dialog::text(
            &self.dialog,
            &["text", "-p", "-t", "Bitwarden", "-i", "Master password"],
        )
        .map(|password| password.map(Proof::Password))
        .map_err(|_| "could not ask for the master password (pkg install termux-api)".into())
    }
}

/// The Bitwarden desktop app, which proves the user itself when bw unlocks,
/// as Windows Hello. Nothing gates a cached session: the app's prompt is the
/// one this host has.
pub struct Desktop;

impl Prompts for Desktop {
    fn fingerprint(&self) -> Result<(), String> {
        Ok(())
    }

    fn proof(&self) -> Result<Option<Proof>, String> {
        Ok(Some(Proof::Desktop))
    }
}

#[cfg(test)]
mod tests {
    use super::{Desktop, Fingerprint, Prompts, Proof, Termux};
    use gtbuchanan_test_utils::Sandbox;

    #[test]
    fn uses_a_cached_session_without_a_prompt_from_the_desktop_app() {
        assert_eq!(Desktop.fingerprint(), Ok(()));
    }

    #[test]
    fn unlocks_through_the_desktop_app() {
        assert_eq!(Desktop.proof(), Ok(Some(Proof::Desktop)));
    }

    fn termux(sandbox: &Sandbox, fingerprint: &str, dialog: &str) -> Termux {
        Termux {
            fingerprint: Fingerprint::Required(
                sandbox.answering_stub("bin/fingerprint", fingerprint),
            ),
            dialog: sandbox.answering_stub("bin/dialog", dialog),
        }
    }

    #[test]
    fn passes_once_the_sensor_authenticates() {
        let sandbox = Sandbox::new();
        let prompts = termux(&sandbox, r#"{"auth_result":"AUTH_RESULT_SUCCESS"}"#, "");
        assert_eq!(sandbox.spawning(|| prompts.fingerprint()), Ok(()));
    }

    #[test]
    fn fails_when_the_sensor_does_not_authenticate() {
        let sandbox = Sandbox::new();
        let prompts = termux(&sandbox, r#"{"auth_result":"AUTH_RESULT_FAILURE"}"#, "");
        assert!(sandbox.spawning(|| prompts.fingerprint()).is_err());
    }

    #[test]
    fn fails_when_the_sensor_reports_nothing() {
        let sandbox = Sandbox::new();
        let prompts = termux(&sandbox, "", "");
        assert!(sandbox.spawning(|| prompts.fingerprint()).is_err());
    }

    #[test]
    fn fails_when_the_sensor_cannot_be_asked() {
        let sandbox = Sandbox::new();
        let prompts = Termux {
            fingerprint: Fingerprint::Required(sandbox.root().join("bin/absent")),
            dialog: sandbox.root().join("bin/absent"),
        };
        assert!(sandbox.spawning(|| prompts.fingerprint()).is_err());
    }

    #[test]
    fn passes_without_asking_when_the_gate_is_skipped() {
        let sandbox = Sandbox::new();
        let prompts = Termux {
            fingerprint: Fingerprint::Skipped,
            dialog: sandbox.root().join("bin/absent"),
        };
        assert_eq!(sandbox.spawning(|| prompts.fingerprint()), Ok(()));
    }

    #[test]
    fn returns_the_password_entered() {
        let sandbox = Sandbox::new();
        let prompts = termux(&sandbox, "", r#"{"code":-1,"text":"hunter2"}"#);
        assert_eq!(
            sandbox.spawning(|| prompts.proof()),
            Ok(Some(Proof::Password("hunter2".into())))
        );
    }

    #[test]
    fn asks_for_the_password_in_a_hidden_field() {
        let sandbox = Sandbox::new();
        let prompts = termux(&sandbox, "", r#"{"code":-1,"text":"hunter2"}"#);

        let _ = sandbox.spawning(|| prompts.proof());

        assert_eq!(
            sandbox.recorded_args("bin/dialog"),
            Some(vec![
                "text".into(),
                "-p".into(),
                "-t".into(),
                "Bitwarden".into(),
                "-i".into(),
                "Master password".into()
            ])
        );
    }

    #[test]
    fn has_no_password_when_the_dialog_is_cancelled() {
        let sandbox = Sandbox::new();
        let prompts = termux(&sandbox, "", r#"{"code":-2,"text":""}"#);
        assert_eq!(sandbox.spawning(|| prompts.proof()), Ok(None));
    }

    #[test]
    fn has_no_password_when_the_dialog_reports_nothing() {
        let sandbox = Sandbox::new();
        let prompts = termux(&sandbox, "", "");
        assert_eq!(sandbox.spawning(|| prompts.proof()), Ok(None));
    }

    #[test]
    fn fails_when_the_dialog_cannot_be_raised() {
        let sandbox = Sandbox::new();
        let prompts = Termux {
            fingerprint: Fingerprint::Skipped,
            dialog: sandbox.root().join("bin/absent"),
        };
        assert!(sandbox.spawning(|| prompts.proof()).is_err());
    }
}
