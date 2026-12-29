//! The Termux side: Termux:API's dialogs.

use crate::app::Dialog;
use std::path::PathBuf;

/// Termux:API's native dialogs, which reach the user although ssh owns this
/// process's stdout and may have redirected its stdin.
pub struct TermuxDialog {
    /// `termux-dialog`.
    pub program: PathBuf,
}

impl TermuxDialog {
    /* The text the user entered or the button they pressed, or nothing when
     * the dialog couldn't be raised or reported nothing. */
    fn text(&self, args: &[&str]) -> Option<String> {
        dotfiles_termux::dialog::text(&self.program, args)
            .ok()
            .flatten()
    }
}

impl Dialog for TermuxDialog {
    /* A confirm dialog renders its hint as wrapped body text, fingerprint
     * included. A text field would take ssh's third answer, a pasted
     * fingerprint, but draws its hint as a placeholder: truncated, and erased
     * once typing starts, leaving nothing to compare against. */
    fn confirm(&self, question: &str) -> bool {
        self.text(&["confirm", "-t", "SSH Host Key", "-i", question])
            .is_some_and(|text| text == "yes")
    }

    fn secret(&self, prompt: &str) -> Option<String> {
        self.text(&["text", "-p", "-t", "SSH", "-i", prompt])
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::TermuxDialog;
    use crate::app::Dialog;
    use gtbuchanan_test_utils::Sandbox;

    fn dialog(sandbox: &Sandbox, answer: &str) -> TermuxDialog {
        TermuxDialog {
            program: sandbox.answering_stub("bin/termux-dialog", answer),
        }
    }

    fn absent(sandbox: &Sandbox) -> TermuxDialog {
        TermuxDialog {
            program: sandbox.root().join("bin/absent"),
        }
    }

    #[test]
    fn confirms_on_yes() {
        let sandbox = Sandbox::new();
        let dialog = dialog(&sandbox, r#"{"code":-1,"text":"yes"}"#);
        assert!(sandbox.spawning(|| dialog.confirm("continue?")));
    }

    #[test]
    fn declines_on_no() {
        let sandbox = Sandbox::new();
        let dialog = dialog(&sandbox, r#"{"code":-1,"text":"no"}"#);
        assert!(!sandbox.spawning(|| dialog.confirm("continue?")));
    }

    #[test]
    fn declines_when_the_dialog_reports_nothing() {
        let sandbox = Sandbox::new();
        let dialog = dialog(&sandbox, "");
        assert!(!sandbox.spawning(|| dialog.confirm("continue?")));
    }

    #[test]
    fn declines_when_the_dialog_cannot_be_raised() {
        let sandbox = Sandbox::new();
        let dialog = absent(&sandbox);
        assert!(!sandbox.spawning(|| dialog.confirm("continue?")));
    }

    #[test]
    fn shows_the_question_as_the_confirm_dialog_body() {
        /* A confirm dialog renders its hint as wrapped body text, so the
         * fingerprint stays legible; a text field's hint truncates. */
        let sandbox = Sandbox::new();
        let dialog = dialog(&sandbox, r#"{"code":-1,"text":"no"}"#);
        let _ = sandbox.spawning(|| dialog.confirm("continue?"));
        assert_eq!(
            sandbox.recorded_args("bin/termux-dialog"),
            Some(vec![
                "confirm".into(),
                "-t".into(),
                "SSH Host Key".into(),
                "-i".into(),
                "continue?".into()
            ])
        );
    }

    #[test]
    fn returns_what_was_typed() {
        let sandbox = Sandbox::new();
        let dialog = dialog(&sandbox, r#"{"code":-1,"text":"phrase"}"#);
        assert_eq!(
            sandbox.spawning(|| dialog.secret("Enter passphrase")),
            Some("phrase".into())
        );
    }

    #[test]
    fn asks_in_a_masked_field() {
        let sandbox = Sandbox::new();
        let dialog = dialog(&sandbox, r#"{"code":-1,"text":"phrase"}"#);
        let _ = sandbox.spawning(|| dialog.secret("Enter passphrase"));
        assert_eq!(
            sandbox.recorded_args("bin/termux-dialog"),
            Some(vec![
                "text".into(),
                "-p".into(),
                "-t".into(),
                "SSH".into(),
                "-i".into(),
                "Enter passphrase".into()
            ])
        );
    }

    #[test]
    fn has_no_secret_when_nothing_was_typed() {
        let sandbox = Sandbox::new();
        let dialog = dialog(&sandbox, r#"{"code":-2,"text":""}"#);
        assert_eq!(sandbox.spawning(|| dialog.secret("Enter passphrase")), None);
    }

    #[test]
    fn has_no_secret_when_the_dialog_cannot_be_raised() {
        let sandbox = Sandbox::new();
        let dialog = absent(&sandbox);
        assert_eq!(sandbox.spawning(|| dialog.secret("Enter passphrase")), None);
    }
}
