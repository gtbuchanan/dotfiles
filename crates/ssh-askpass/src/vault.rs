//! Host passwords from the vault, through the bw wrapper's session.

use crate::app::Passwords;
use crate::prompt::{HostChoice, candidates, choose, hostname};
use dotfiles_vault::bw::Vault;
use std::path::PathBuf;
use std::process::{Command, Stdio};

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

#[cfg(test)]
mod tests {
    use super::VaultPasswords;
    use crate::app::Passwords;
    use dotfiles_vault::bw::Vault;
    use gtbuchanan_test_utils::Sandbox;

    /* Native stubs for the bw wrapper, bw and ssh. The wrapper prints a
     * session unless `locked`; bw prints `items` for every call, which the
     * vault discards for its sync; ssh -G prints `hostname` as the resolved
     * name. */
    fn passwords(sandbox: &Sandbox, locked: bool, items: &str, hostname: &str) -> VaultPasswords {
        let session = if locked {
            sandbox.failing_stub("bin/session", 1)
        } else {
            sandbox.answering_stub("bin/session", "s3ss")
        };
        VaultPasswords {
            vault: Vault::through_wrapper(session, sandbox.answering_stub("bin/bw", items)),
            ssh: sandbox.answering_stub(
                "bin/ssh",
                &format!("user u\nhostname {hostname}\nport 22\n"),
            ),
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
        let args = sandbox.recorded_args("bin/bw").unwrap_or_default();
        assert!(
            args.windows(2)
                .any(|pair| pair == ["--search".to_owned(), "sw01".to_owned()]),
            "{args:?}"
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
