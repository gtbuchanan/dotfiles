//! The native Android dialogs the session cache raises: a fingerprint before
//! a cached session is used, and the master password when there is none.
//!
//! Native dialogs rather than terminal input, as `pinentry-termux` and
//! `ssh-askpass-termux` use: they reach the user when stdin is a pipe, as it
//! is when git drives ssh, and autofill can target a real field.

use std::path::PathBuf;
use std::process::{Command, Stdio};

/// What the session cache asks of the user.
pub trait Prompts {
    /// Succeeds once the user touches the sensor.
    ///
    /// # Errors
    ///
    /// When authentication fails or can't be asked for.
    fn fingerprint(&self) -> Result<(), String>;

    /// The master password, or `None` when the dialog was cancelled.
    ///
    /// # Errors
    ///
    /// When the dialog can't be raised.
    fn master_password(&self) -> Result<Option<String>, String>;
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
        let output = dialog_output(Command::new(program).args([
            "-t",
            "Bitwarden",
            "-d",
            "Authenticate to use the cached vault session",
        ]))
        .ok_or("could not ask for a fingerprint (pkg install termux-api)")?;
        serde_json::from_slice::<Answer>(&output)
            .ok()
            .filter(|answer| answer.auth_result == "AUTH_RESULT_SUCCESS")
            .map(|_| ())
            .ok_or_else(|| "fingerprint authentication failed".into())
    }

    fn master_password(&self) -> Result<Option<String>, String> {
        #[derive(serde::Deserialize)]
        struct Answer {
            text: String,
        }
        let output = dialog_output(Command::new(&self.dialog).args([
            "text",
            "-p",
            "-t",
            "Bitwarden",
            "-i",
            "Master password",
        ]))
        .ok_or("could not ask for the master password (pkg install termux-api)")?;
        Ok(serde_json::from_slice::<Answer>(&output)
            .ok()
            .map(|answer| answer.text)
            .filter(|text| !text.is_empty()))
    }
}

/* Termux:API reports through stdout alone; its stderr is noise. */
fn dialog_output(command: &mut Command) -> Option<Vec<u8>> {
    command
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .map(|output| output.stdout)
}

#[cfg(all(test, unix))]
mod tests {
    use super::{Fingerprint, Prompts, Termux};
    use dotfiles_test_utils::Sandbox;

    /* Stubs that record their arguments, one per line, and print what the
     * test hands them. The sandbox's path is written in, since the prompts
     * run them outside its environment. */
    fn termux(sandbox: &Sandbox, fingerprint: &str, dialog: &str) -> Termux {
        let root = sandbox.root().display();
        for (name, output) in [("fingerprint", fingerprint), ("dialog", dialog)] {
            sandbox.stub(
                &format!("bin/{name}"),
                &format!(
                    "for arg in \"$@\"; do printf '%s\\n' \"$arg\"; done >'{root}/{name}.args'\nprintf '%s' '{output}'\n"
                ),
            );
        }
        Termux {
            fingerprint: Fingerprint::Required(sandbox.root().join("bin/fingerprint")),
            dialog: sandbox.root().join("bin/dialog"),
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
            sandbox.spawning(|| prompts.master_password()),
            Ok(Some("hunter2".into()))
        );
    }

    #[test]
    fn asks_for_the_password_in_a_hidden_field() {
        let sandbox = Sandbox::new();
        let prompts = termux(&sandbox, "", r#"{"code":-1,"text":"hunter2"}"#);

        let _ = sandbox.spawning(|| prompts.master_password());

        assert_eq!(
            sandbox.read("dialog.args").as_deref(),
            Some("text\n-p\n-t\nBitwarden\n-i\nMaster password\n")
        );
    }

    #[test]
    fn has_no_password_when_the_dialog_is_cancelled() {
        let sandbox = Sandbox::new();
        let prompts = termux(&sandbox, "", r#"{"code":-2,"text":""}"#);
        assert_eq!(sandbox.spawning(|| prompts.master_password()), Ok(None));
    }

    #[test]
    fn has_no_password_when_the_dialog_reports_nothing() {
        let sandbox = Sandbox::new();
        let prompts = termux(&sandbox, "", "");
        assert_eq!(sandbox.spawning(|| prompts.master_password()), Ok(None));
    }

    #[test]
    fn fails_when_the_dialog_cannot_be_raised() {
        let sandbox = Sandbox::new();
        let prompts = Termux {
            fingerprint: Fingerprint::Skipped,
            dialog: sandbox.root().join("bin/absent"),
        };
        assert!(sandbox.spawning(|| prompts.master_password()).is_err());
    }
}
