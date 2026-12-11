//! The Termux side: Termux:API's dialogs, and the vault through the bw
//! wrapper's session.

use crate::app::{Dialog, Passwords};
use crate::prompt::{HostChoice, candidates, choose, hostname};
use dotfiles_vault::bw::Vault;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// Termux:API's native dialogs, which reach the user although ssh owns this
/// process's stdout and may have redirected its stdin.
pub struct TermuxDialog {
    /// `termux-dialog`.
    pub program: PathBuf,
}

impl TermuxDialog {
    /* The text the user entered or the button they pressed, or nothing when
     * the dialog couldn't be raised or reported nothing. Termux:API reports
     * through stdout alone; its stderr is noise. */
    fn text(&self, args: &[&str]) -> Option<String> {
        #[derive(serde::Deserialize)]
        struct Answer {
            text: String,
        }
        let output = Command::new(&self.program)
            .args(args)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        serde_json::from_slice::<Answer>(&output.stdout)
            .ok()
            .map(|answer| answer.text)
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
            .filter(|text| !text.is_empty())
    }
}

/// Host passwords from the vault, matched against every spelling of the
/// host that ssh's own config gives.
pub struct VaultPasswords {
    pub vault: Vault,
    /// `ssh`, asked to resolve a host through its config with `-G`.
    pub ssh: PathBuf,
}

impl VaultPasswords {
    /* `ssh -G` only parses the config; it doesn't connect. */
    fn resolve(&self, host: &str) -> Option<String> {
        let output = Command::new(&self.ssh)
            .args(["-G", host])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        hostname(&String::from_utf8_lossy(&output.stdout))
    }
}

impl Passwords for VaultPasswords {
    /* One search, by the short name, covers every spelling: each bw call
     * costs seconds of Node startup before it touches the vault. The search
     * syncs first, so a password rotated elsewhere is never served stale. */
    fn password(&self, host: &str) -> Result<String, String> {
        let session = self.vault.session()?;
        let candidates = candidates(host, self.resolve(host).as_deref());
        let short = host.split('.').next().unwrap_or(host);
        match choose(&self.vault.search(&session, short)?, &candidates) {
            HostChoice::One(password) => Ok(password),
            HostChoice::Ambiguous(count) => {
                Err(format!("{count} items match {host}; refusing to guess"))
            }
            HostChoice::Nothing => Err(format!("no vault item for {host}")),
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::{TermuxDialog, VaultPasswords};
    use crate::app::{Dialog, Passwords};
    use dotfiles_test_utils::Sandbox;
    use dotfiles_vault::bw::Vault;

    /* A dialog stub that records its arguments, one per line, and prints
     * what the test hands it. The sandbox's path is written in, since the
     * dialog runs outside its environment. */
    fn dialog(sandbox: &Sandbox, output: &str) -> TermuxDialog {
        let root = sandbox.root().display();
        sandbox.stub(
            "bin/termux-dialog",
            &format!(
                "for arg in \"$@\"; do printf '%s\\n' \"$arg\"; done >'{root}/dialog.args'\nprintf '%s' '{output}'\n"
            ),
        );
        TermuxDialog {
            program: sandbox.root().join("bin/termux-dialog"),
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
            sandbox.read("dialog.args").as_deref(),
            Some("confirm\n-t\nSSH Host Key\n-i\ncontinue?\n")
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
            sandbox.read("dialog.args").as_deref(),
            Some("text\n-p\n-t\nSSH\n-i\nEnter passphrase\n")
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

    /* Stubs for the bw wrapper, bw and ssh. The wrapper prints a session
     * unless `locked`; bw records its arguments and prints `items` for a
     * listing; ssh -G prints `hostname` as the resolved name. */
    fn passwords(sandbox: &Sandbox, locked: bool, items: &str, hostname: &str) -> VaultPasswords {
        let root = sandbox.root().display();
        sandbox.stub(
            "bin/session",
            if locked { "exit 1\n" } else { "printf s3ss\n" },
        );
        sandbox.stub(
            "bin/bw",
            &format!(
                "printf '%s\\n' \"$*\" >>'{root}/bw.calls'\n[ \"$1\" = list ] || exit 0\nprintf '%s' '{items}'\n"
            ),
        );
        sandbox.stub(
            "bin/ssh",
            &format!("printf 'user u\\nhostname {hostname}\\nport 22\\n'\n"),
        );
        VaultPasswords {
            vault: Vault {
                session_program: sandbox.root().join("bin/session"),
                bw: sandbox.root().join("bin/bw"),
            },
            ssh: sandbox.root().join("bin/ssh"),
        }
    }

    fn login(uri: &str, password: &str) -> String {
        format!(r#"{{"login":{{"uris":[{{"uri":"{uri}"}}],"password":"{password}"}}}}"#)
    }

    #[test]
    fn answers_with_the_password_of_the_matching_item() {
        let sandbox = Sandbox::new();
        let items = format!("[{}]", login("ssh://sw01.lan", "hunter2"));
        let passwords = passwords(&sandbox, false, &items, "sw01.lan");
        assert_eq!(
            sandbox.spawning(|| passwords.password("sw01.lan")),
            Ok("hunter2".into())
        );
    }

    #[test]
    fn searches_the_short_name() {
        /* One search covers every spelling, since each bw call costs
         * seconds of Node startup. */
        let sandbox = Sandbox::new();
        let passwords = passwords(&sandbox, false, "[]", "sw01.lan");
        let _ = sandbox.spawning(|| passwords.password("sw01.lan"));
        assert!(
            sandbox
                .read("bw.calls")
                .unwrap_or_default()
                .contains("list items --search sw01 "),
            "{:?}",
            sandbox.read("bw.calls")
        );
    }

    #[test]
    fn matches_the_name_ssh_resolves_an_alias_to() {
        let sandbox = Sandbox::new();
        let items = format!("[{}]", login("ssh://sw01.example.com", "hunter2"));
        let passwords = passwords(&sandbox, false, &items, "sw01.example.com");
        assert_eq!(
            sandbox.spawning(|| passwords.password("sw01")),
            Ok("hunter2".into())
        );
    }

    #[test]
    fn refuses_two_matching_items() {
        let sandbox = Sandbox::new();
        let items = format!(
            "[{},{}]",
            login("ssh://sw01", "a"),
            login("ssh://sw01", "b")
        );
        let passwords = passwords(&sandbox, false, &items, "sw01");
        assert_eq!(
            sandbox.spawning(|| passwords.password("sw01")),
            Err("2 items match sw01; refusing to guess".into())
        );
    }

    #[test]
    fn reports_a_host_with_no_item() {
        let sandbox = Sandbox::new();
        let passwords = passwords(&sandbox, false, "[]", "sw01");
        assert_eq!(
            sandbox.spawning(|| passwords.password("sw01")),
            Err("no vault item for sw01".into())
        );
    }

    #[test]
    fn reports_a_vault_that_will_not_unlock() {
        let sandbox = Sandbox::new();
        let passwords = passwords(&sandbox, true, "[]", "sw01");
        assert_eq!(
            sandbox.spawning(|| passwords.password("sw01")),
            Err("could not unlock the vault".into())
        );
    }
}
