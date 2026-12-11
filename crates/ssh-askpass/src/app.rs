//! Answering one prompt: the dialog to raise, and when the vault answers
//! instead.

use crate::prompt::{Prompt, classify};
use std::io::Write;

/// The native dialogs the user answers.
pub trait Dialog {
    /// Whether the user confirmed `question`. Anything but an explicit yes,
    /// a dismissed dialog included, is a no.
    fn confirm(&self, question: &str) -> bool;

    /// What the user typed into a masked field for `prompt`, or `None` when
    /// they cancelled or typed nothing.
    fn secret(&self, prompt: &str) -> Option<String>;
}

/// Host passwords kept in the vault.
pub trait Passwords {
    /// The password of the one vault item for `host`.
    ///
    /// # Errors
    ///
    /// Why the vault didn't answer, for a person running this by hand.
    fn password(&self, host: &str) -> Result<String, String>;
}

/// The answer to `prompt`, or `None` when the user gave none. Diagnostics go
/// to `err`, since ssh reads stdout as the answer.
pub fn answer(
    prompt: &str,
    dialog: &dyn Dialog,
    passwords: &dyn Passwords,
    err: &mut dyn Write,
) -> Option<String> {
    match classify(prompt) {
        /* Never accepted by default: an unverified host key is the one
         * answer that can't be taken back. */
        Prompt::HostKey(question) => Some(
            if dialog.confirm(&question) {
                "yes"
            } else {
                "no"
            }
            .into(),
        ),
        Prompt::Password(host) => match passwords.password(&host) {
            Ok(password) => Some(password),
            Err(reason) => {
                let _ = writeln!(err, "ssh-askpass: {reason}; prompting");
                dialog.secret(prompt)
            }
        },
        Prompt::Other => dialog.secret(prompt),
    }
}

#[cfg(test)]
mod tests {
    use super::{Dialog, Passwords, answer};
    use std::cell::RefCell;

    #[derive(Default)]
    struct FakeDialog {
        confirms: bool,
        typed: Option<String>,
        asked: RefCell<Vec<String>>,
    }

    impl Dialog for FakeDialog {
        fn confirm(&self, question: &str) -> bool {
            self.asked.borrow_mut().push(format!("confirm: {question}"));
            self.confirms
        }

        fn secret(&self, prompt: &str) -> Option<String> {
            self.asked.borrow_mut().push(format!("secret: {prompt}"));
            self.typed.clone()
        }
    }

    struct FakeVault(Result<String, String>);

    impl Passwords for FakeVault {
        fn password(&self, _host: &str) -> Result<String, String> {
            self.0.clone()
        }
    }

    fn typed(text: &str) -> FakeDialog {
        FakeDialog {
            typed: Some(text.into()),
            ..FakeDialog::default()
        }
    }

    fn no_item() -> FakeVault {
        FakeVault(Err("no vault item for sw01".into()))
    }

    const PASSWORD_PROMPT: &str = "admin@sw01's password: ";

    #[test]
    fn answers_yes_when_the_host_key_is_confirmed() {
        let dialog = FakeDialog {
            confirms: true,
            ..FakeDialog::default()
        };
        assert_eq!(
            answer("continue (yes/no)?", &dialog, &no_item(), &mut Vec::new()),
            Some("yes".into())
        );
    }

    #[test]
    fn answers_no_when_the_host_key_is_declined() {
        assert_eq!(
            answer(
                "continue (yes/no)?",
                &FakeDialog::default(),
                &no_item(),
                &mut Vec::new()
            ),
            Some("no".into())
        );
    }

    #[test]
    fn shows_the_host_key_question_without_the_fingerprint_answer() {
        let dialog = FakeDialog::default();
        let _ = answer(
            "continue (yes/no/[fingerprint])?",
            &dialog,
            &no_item(),
            &mut Vec::new(),
        );
        assert_eq!(*dialog.asked.borrow(), ["confirm: continue (yes/no)?"]);
    }

    #[test]
    fn answers_a_password_prompt_from_the_vault() {
        let vault = FakeVault(Ok("hunter2".into()));
        assert_eq!(
            answer(PASSWORD_PROMPT, &typed("typed"), &vault, &mut Vec::new()),
            Some("hunter2".into())
        );
    }

    #[test]
    fn raises_no_dialog_when_the_vault_answers() {
        let dialog = typed("typed");
        let vault = FakeVault(Ok("hunter2".into()));
        let _ = answer(PASSWORD_PROMPT, &dialog, &vault, &mut Vec::new());
        assert!(dialog.asked.borrow().is_empty());
    }

    #[test]
    fn asks_for_the_password_when_the_vault_has_none() {
        assert_eq!(
            answer(
                PASSWORD_PROMPT,
                &typed("typed"),
                &no_item(),
                &mut Vec::new()
            ),
            Some("typed".into())
        );
    }

    #[test]
    fn says_why_the_vault_did_not_answer() {
        let mut err = Vec::new();
        let _ = answer(PASSWORD_PROMPT, &typed("typed"), &no_item(), &mut err);
        assert_eq!(
            String::from_utf8_lossy(&err),
            "ssh-askpass: no vault item for sw01; prompting\n"
        );
    }

    #[test]
    fn asks_for_a_passphrase_in_a_masked_field() {
        let dialog = typed("phrase");
        let _ = answer("Enter passphrase", &dialog, &no_item(), &mut Vec::new());
        assert_eq!(*dialog.asked.borrow(), ["secret: Enter passphrase"]);
    }

    #[test]
    fn answers_a_passphrase_with_what_was_typed() {
        assert_eq!(
            answer(
                "Enter passphrase",
                &typed("phrase"),
                &no_item(),
                &mut Vec::new()
            ),
            Some("phrase".into())
        );
    }

    #[test]
    fn has_no_answer_when_the_dialog_is_cancelled() {
        assert_eq!(
            answer(
                "Enter passphrase",
                &FakeDialog::default(),
                &no_item(),
                &mut Vec::new()
            ),
            None
        );
    }
}
