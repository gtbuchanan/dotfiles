//! Termux:API's dialogs, which reach the user when stdin is a pipe, as it is
//! when git drives ssh, and where autofill can target a real field.

use std::path::Path;
use std::process::{Command, Stdio};

/// What a Termux:API `command` reports. It reports through stdout alone;
/// its stderr is noise, and it reads nothing from stdin.
///
/// # Errors
///
/// When the command can't run.
pub fn output(command: &mut Command) -> std::io::Result<Vec<u8>> {
    command
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map(|output| output.stdout)
}

/// The text the user entered in, or the button they pressed on, the
/// `termux-dialog` at `program` raised with `args`; `None` when they entered
/// nothing or the dialog reported nothing.
///
/// # Errors
///
/// When the dialog can't be raised.
pub fn text(program: &Path, args: &[&str]) -> std::io::Result<Option<String>> {
    let answer = output(Command::new(program).args(args))?;
    Ok(serde_json::from_slice::<serde_json::Value>(&answer)
        .ok()
        .and_then(|answer| answer["text"].as_str().map(str::to_owned))
        .filter(|text| !text.is_empty()))
}

#[cfg(all(test, unix))]
mod tests {
    use super::{output, text};
    use dotfiles_test_utils::Sandbox;
    use std::process::Command;

    /* A dialog stub that records its arguments, one per line, and prints
     * what the test hands it. The sandbox's path is written in, since the
     * dialog runs outside its environment. */
    fn dialog(sandbox: &Sandbox, output: &str) -> std::path::PathBuf {
        let root = sandbox.root().display();
        sandbox.stub(
            "bin/termux-dialog",
            &format!(
                "for arg in \"$@\"; do printf '%s\\n' \"$arg\"; done >'{root}/dialog.args'\nprintf '%s' '{output}'\n"
            ),
        );
        sandbox.root().join("bin/termux-dialog")
    }

    #[test]
    fn reports_what_the_command_printed() {
        let sandbox = Sandbox::new();
        sandbox.stub("bin/api", "printf answer\necho noise >&2\n");
        let command = &mut Command::new(sandbox.root().join("bin/api"));
        assert_eq!(
            sandbox.spawning(|| output(command)).unwrap(),
            b"answer".to_vec(),
        );
    }

    #[test]
    fn fails_when_the_command_cannot_run() {
        let sandbox = Sandbox::new();
        let command = &mut Command::new(sandbox.root().join("bin/absent"));
        assert!(sandbox.spawning(|| output(command)).is_err());
    }

    #[test]
    fn returns_the_text_entered() {
        let sandbox = Sandbox::new();
        let program = dialog(&sandbox, r#"{"code":-1,"text":"hunter2"}"#);
        assert_eq!(
            sandbox.spawning(|| text(&program, &["text"])).unwrap(),
            Some("hunter2".into()),
        );
    }

    #[test]
    fn raises_the_dialog_with_the_arguments_given() {
        let sandbox = Sandbox::new();
        let program = dialog(&sandbox, r#"{"code":-1,"text":"yes"}"#);
        let _ = sandbox.spawning(|| text(&program, &["confirm", "-t", "Title"]));
        assert_eq!(
            sandbox.read("dialog.args").as_deref(),
            Some("confirm\n-t\nTitle\n"),
        );
    }

    #[test]
    fn has_no_text_when_nothing_was_entered() {
        let sandbox = Sandbox::new();
        let program = dialog(&sandbox, r#"{"code":-2,"text":""}"#);
        assert_eq!(
            sandbox.spawning(|| text(&program, &["text"])).unwrap(),
            None
        );
    }

    #[test]
    fn has_no_text_when_the_dialog_reports_nothing() {
        let sandbox = Sandbox::new();
        let program = dialog(&sandbox, "");
        assert_eq!(
            sandbox.spawning(|| text(&program, &["text"])).unwrap(),
            None
        );
    }

    #[test]
    fn fails_when_the_dialog_cannot_be_raised() {
        let sandbox = Sandbox::new();
        let program = sandbox.root().join("bin/absent");
        assert!(sandbox.spawning(|| text(&program, &["text"])).is_err());
    }
}
