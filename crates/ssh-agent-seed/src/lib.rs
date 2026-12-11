//! Loads the SSH private keys held in the Bitwarden vault into ssh-agent.

use dotfiles_vault::select::Item;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// Somewhere a private key can be loaded.
pub trait Agent {
    /// Loads `key`.
    ///
    /// # Errors
    ///
    /// Why the key didn't load.
    fn add(&self, key: &str) -> Result<(), String>;
}

/// The agent `SSH_AUTH_SOCK` names, reached through ssh-add.
pub struct SshAdd {
    pub program: PathBuf,
}

impl Agent for SshAdd {
    /* The key goes to `ssh-add -` on stdin, so it never touches disk or a
     * command line. stdout goes to stderr: start_agent() runs in the shell of
     * every ssh wrapper, whose stdout may be a pipe its caller parses.
     *
     * No lifetime (`-t`): Termux's source-ssh-agent.sh refills an agent that
     * is running but empty with a bare ssh-add, which finds no keys on disk,
     * so a key that expired would leave ssh with none until the agent is
     * killed. */
    fn add(&self, key: &str) -> Result<(), String> {
        let mut child = Command::new(&self.program)
            .arg("-")
            .stdin(Stdio::piped())
            .stdout(std::io::stderr())
            .spawn()
            .map_err(|error| format!("could not run ssh-add: {error}"))?;
        /* OpenSSH rejects a key whose last line isn't terminated, and the
         * vault keeps the key as it was pasted. */
        let ending = if key.ends_with('\n') { "" } else { "\n" };
        let written = child.stdin.take().map_or(Ok(()), |mut stdin| {
            stdin.write_all(key.as_bytes())?;
            stdin.write_all(ending.as_bytes())
        });
        let status = child
            .wait()
            .map_err(|error| format!("could not run ssh-add: {error}"))?;
        written.map_err(|error| format!("could not hand ssh-add the key: {error}"))?;
        status
            .success()
            .then_some(())
            .ok_or_else(|| "ssh-add refused a key".into())
    }
}

/// The private keys `items` hold, skipping items that hold none.
#[must_use]
pub fn private_keys(items: &[Item]) -> Vec<&str> {
    items
        .iter()
        .filter_map(|item| item.ssh_key.as_ref()?.private_key.as_deref())
        .filter(|key| !key.trim().is_empty())
        .collect()
}

/// What a run of [`seed`] did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Seeded {
    /// How many keys the agent took.
    pub loaded: usize,
    /// Why each key it didn't take failed, in the order they were tried.
    pub failures: Vec<String>,
}

/// Loads every key into `agent`. A key that fails doesn't stop the rest.
pub fn seed(keys: &[&str], agent: &impl Agent) -> Seeded {
    keys.iter().fold(Seeded::default(), |mut seeded, key| {
        match agent.add(key) {
            Ok(()) => seeded.loaded += 1,
            Err(reason) => seeded.failures.push(reason),
        }
        seeded
    })
}

#[cfg(test)]
mod tests {
    use super::{Agent, private_keys, seed};
    use dotfiles_vault::select::Item;
    use std::cell::RefCell;

    fn items(json: &str) -> Vec<Item> {
        serde_json::from_str(json).unwrap()
    }

    /* Records each key it's handed, and refuses the ones in `refuses`. */
    #[derive(Default)]
    struct Recording {
        refuses: Vec<&'static str>,
        added: RefCell<Vec<String>>,
    }

    impl Agent for Recording {
        fn add(&self, key: &str) -> Result<(), String> {
            self.added.borrow_mut().push(key.into());
            if self.refuses.contains(&key) {
                Err("refused".into())
            } else {
                Ok(())
            }
        }
    }

    #[test]
    fn takes_the_private_key_of_each_ssh_key_item() {
        let found = items(r#"[{"sshKey":{"privateKey":"one"}},{"sshKey":{"privateKey":"two"}}]"#);
        assert_eq!(private_keys(&found), ["one", "two"]);
    }

    #[test]
    fn skips_items_holding_no_ssh_key() {
        let found = items(
            r#"[{"name":"login","login":{}},{"sshKey":null},{"sshKey":{"privateKey":"key"}}]"#,
        );
        assert_eq!(private_keys(&found), ["key"]);
    }

    #[test]
    fn skips_an_ssh_key_item_whose_private_key_is_blank() {
        let found = items(r#"[{"sshKey":{"privateKey":" "}},{"sshKey":{}}]"#);
        assert_eq!(private_keys(&found), Vec::<&str>::new());
    }

    #[test]
    fn hands_the_agent_every_key() {
        let agent = Recording::default();
        let _ = seed(&["one", "two"], &agent);
        assert_eq!(*agent.added.borrow(), ["one", "two"]);
    }

    #[test]
    fn counts_the_keys_the_agent_took() {
        let agent = Recording {
            refuses: vec!["one"],
            ..Recording::default()
        };
        assert_eq!(seed(&["one", "two", "three"], &agent).loaded, 2);
    }

    #[test]
    fn says_why_each_failed_key_failed() {
        let agent = Recording {
            refuses: vec!["one", "three"],
            ..Recording::default()
        };
        assert_eq!(
            seed(&["one", "two", "three"], &agent).failures,
            ["refused", "refused"]
        );
    }

    #[test]
    fn keeps_loading_after_a_refused_key() {
        let agent = Recording {
            refuses: vec!["one"],
            ..Recording::default()
        };
        let _ = seed(&["one", "two"], &agent);
        assert_eq!(*agent.added.borrow(), ["one", "two"]);
    }
}
