//! The platform's credential store, which derives the key the cache is sealed
//! under from a key that never leaves it.

use crate::seal::Kek;
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, ExitStatus, Stdio};

/// What the cache needs from a platform's credential store.
pub trait Store {
    /// The key-encryption key, or `None` when the store's key is missing or
    /// can't sign. Never creates the key: on a read, a missing key is a miss,
    /// not cause to mint one the cache was never sealed with.
    fn kek(&self) -> Option<Kek>;

    /// Creates the store's key when it doesn't exist yet, so everything
    /// sealed is sealed under a real one.
    ///
    /// # Errors
    ///
    /// When the key doesn't exist and can't be created.
    fn ensure_key(&self) -> Result<(), String>;

    /// Deletes the store's key, leaving every cache sealed under it
    /// permanently unreadable.
    ///
    /// # Errors
    ///
    /// When the key exists and can't be deleted.
    fn delete_key(&self) -> Result<(), String>;

    /// Whether the store holds its key, asked without signing, so it never
    /// raises a prompt or an error notification.
    fn has_key(&self) -> bool;
}

/// The Android hardware keystore, through Termux:API's `termux-keystore`.
/// The key is a non-extractable RSA key, and the KEK is the SHA-256 of its
/// deterministic signature over a fixed context string, so the cache is
/// inert off the device.
pub struct TermuxKeystore {
    pub program: PathBuf,
    pub alias: String,
    pub context: String,
    /// Seconds after a device unlock the key stays usable; `None` for no
    /// window.
    pub validity: Option<u32>,
}

impl TermuxKeystore {
    /// The keystore key named `alias`, signing `context` to derive the KEK.
    #[must_use]
    pub fn new(alias: &str, context: &str) -> Self {
        Self {
            program: PathBuf::from("termux-keystore"),
            alias: alias.into(),
            context: context.into(),
            validity: None,
        }
    }
}

impl TermuxKeystore {
    fn run(&self, args: &[&str]) -> Command {
        let mut command = Command::new(&self.program);
        command
            .args(args)
            .stdin(Stdio::null())
            .stderr(Stdio::null());
        command
    }
}

impl Store for TermuxKeystore {
    /* termux-keystore reports a missing alias by printing nothing and exiting
     * 0, so an empty signature is refused here: folded, it would be the
     * SHA-256 of nothing, a key anyone can compute, and a cache sealed under
     * it would round-trip perfectly while bound to nothing. */
    fn kek(&self) -> Option<Kek> {
        let mut child = self
            .run(&["sign", &self.alias, "SHA256withRSA"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .ok()?;
        let written = child.stdin.take()?.write_all(self.context.as_bytes());
        let output = child.wait_with_output().ok()?;
        let signature = (written.is_ok() && output.status.success()).then_some(output.stdout)?;
        (!signature.is_empty()).then(|| Sha256::digest(&signature).into())
    }

    /* Probes with `list` rather than letting a sign fail: signing a missing
     * alias costs an error notification and reports nothing. A validity
     * window is opt-in: it expires relative to the last device unlock, so on
     * a device left unlocked it strands the cache mid-session. */
    fn ensure_key(&self) -> Result<(), String> {
        if self.has_key() {
            return Ok(());
        }
        let validity = self.validity.map(|seconds| seconds.to_string());
        self.run(&["generate", &self.alias, "-a", "RSA", "-s", "2048"])
            .args(validity.iter().flat_map(|seconds| ["-u", seconds]))
            .stdout(Stdio::null())
            .status()
            .ok()
            .filter(ExitStatus::success)
            .map(|_| ())
            .ok_or_else(|| "could not create the hardware key".into())
    }

    fn delete_key(&self) -> Result<(), String> {
        self.run(&["delete", &self.alias])
            .stdout(Stdio::null())
            .status()
            .ok()
            .filter(ExitStatus::success)
            .map(|_| ())
            .ok_or_else(|| "could not delete the hardware key".into())
    }

    fn has_key(&self) -> bool {
        #[derive(serde::Deserialize)]
        struct Entry {
            alias: String,
        }
        self.run(&["list"])
            .output()
            .ok()
            .and_then(|output| serde_json::from_slice::<Vec<Entry>>(&output.stdout).ok())
            .is_some_and(|entries| entries.iter().any(|entry| entry.alias == self.alias))
    }
}

/// The store on an OS with none built yet: nothing derives a key, so every
/// read misses and every keep fails with the reason.
pub struct Unsupported;

impl Store for Unsupported {
    fn kek(&self) -> Option<Kek> {
        None
    }

    fn ensure_key(&self) -> Result<(), String> {
        Err("this OS has no credential store yet".into())
    }

    fn delete_key(&self) -> Result<(), String> {
        Ok(())
    }

    fn has_key(&self) -> bool {
        false
    }
}

/// A store held in memory, for tests of what uses one.
#[cfg(test)]
pub mod fake {
    use super::Store;
    use crate::seal::Kek;
    use std::cell::Cell;
    use std::rc::Rc;

    /// Clones share what they record, so a test can hand one to code that
    /// takes ownership and still read what happened.
    #[derive(Clone)]
    pub struct FakeStore {
        pub kek: Option<Kek>,
        pub creatable: bool,
        pub deletable: bool,
        pub ensured: Rc<Cell<u32>>,
        pub deleted: Rc<Cell<bool>>,
    }

    impl Store for FakeStore {
        fn kek(&self) -> Option<Kek> {
            self.kek
        }

        fn ensure_key(&self) -> Result<(), String> {
            self.ensured.set(self.ensured.get() + 1);
            if self.creatable {
                Ok(())
            } else {
                Err("no key".into())
            }
        }

        fn delete_key(&self) -> Result<(), String> {
            if self.deletable {
                self.deleted.set(true);
                Ok(())
            } else {
                Err("could not delete the key".into())
            }
        }

        fn has_key(&self) -> bool {
            self.kek.is_some()
        }
    }

    /// A store whose key derives to `kek` and can always be created.
    #[must_use]
    pub fn store(kek: Option<Kek>) -> FakeStore {
        FakeStore {
            kek,
            creatable: true,
            deletable: true,
            ensured: Rc::new(Cell::new(0)),
            deleted: Rc::new(Cell::new(false)),
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::{Store, TermuxKeystore};
    use dotfiles_test_utils::Sandbox;
    use sha2::{Digest, Sha256};

    /* A termux-keystore stub that records each call's arguments and what
     * `sign` read, and answers with the shell assignments in `answers`:
     * STUB_LIST for `list`, STUB_SIGNATURE for `sign`, STUB_EXIT for the
     * status. The store runs it outside the sandbox's environment, so the
     * sandbox's path is written into the script. */
    fn keystore(sandbox: &Sandbox, answers: &str) -> TermuxKeystore {
        sandbox.stub(
            "bin/termux-keystore",
            &format!(
                r#"SANDBOX='{}' {answers}
printf '%s\n' "$*" >>"$SANDBOX/calls"
case $1 in
list) printf '%s' "${{STUB_LIST:-[]}}" ;;
sign) cat >"$SANDBOX/signed"; printf '%s' "$STUB_SIGNATURE" ;;
esac
exit "${{STUB_EXIT:-0}}"
"#,
                sandbox.root().display()
            ),
        );
        TermuxKeystore {
            program: sandbox.root().join("bin/termux-keystore"),
            alias: "vault-test".into(),
            context: "vault-test/v1".into(),
            validity: None,
        }
    }

    #[test]
    fn derives_the_kek_from_the_signature() {
        let sandbox = Sandbox::new();
        let store = keystore(&sandbox, "STUB_SIGNATURE=sig");
        let expected: [u8; 32] = Sha256::digest(b"sig").into();
        assert_eq!(sandbox.spawning(|| store.kek()), Some(expected));
    }

    #[test]
    fn signs_the_context_with_the_alias() {
        let sandbox = Sandbox::new();
        let store = keystore(&sandbox, "STUB_SIGNATURE=sig");

        let _ = sandbox.spawning(|| store.kek());

        assert_eq!(
            sandbox.read("calls").as_deref(),
            Some("sign vault-test SHA256withRSA\n")
        );
        assert_eq!(sandbox.read("signed").as_deref(), Some("vault-test/v1"));
    }

    #[test]
    fn has_no_kek_when_the_signature_is_empty() {
        /* termux-keystore reports a missing alias by printing nothing and
         * exiting 0. Folded, that is the SHA-256 of nothing, which anyone can
         * compute. */
        let sandbox = Sandbox::new();
        let store = keystore(&sandbox, "STUB_SIGNATURE=");
        assert_eq!(sandbox.spawning(|| store.kek()), None);
    }

    #[test]
    fn has_no_kek_when_signing_fails() {
        let sandbox = Sandbox::new();
        let store = keystore(&sandbox, "STUB_SIGNATURE=sig STUB_EXIT=1");
        assert_eq!(sandbox.spawning(|| store.kek()), None);
    }

    #[test]
    fn creates_the_key_when_the_store_lacks_it() {
        let sandbox = Sandbox::new();
        let store = keystore(&sandbox, r#"STUB_LIST='[{"alias":"other"}]'"#);

        assert_eq!(sandbox.spawning(|| store.ensure_key()), Ok(()));

        assert_eq!(
            sandbox.read("calls").as_deref(),
            Some("list\ngenerate vault-test -a RSA -s 2048\n")
        );
    }

    #[test]
    fn creates_the_key_with_the_validity_window_asked_for() {
        let sandbox = Sandbox::new();
        let store = TermuxKeystore {
            validity: Some(300),
            ..keystore(&sandbox, "")
        };

        let _ = sandbox.spawning(|| store.ensure_key());

        assert_eq!(
            sandbox.read("calls").as_deref(),
            Some("list\ngenerate vault-test -a RSA -s 2048 -u 300\n")
        );
    }

    #[test]
    fn leaves_an_existing_key_alone() {
        let sandbox = Sandbox::new();
        let store = keystore(&sandbox, r#"STUB_LIST='[{"alias":"vault-test"}]'"#);

        assert_eq!(sandbox.spawning(|| store.ensure_key()), Ok(()));

        assert_eq!(sandbox.read("calls").as_deref(), Some("list\n"));
    }

    #[test]
    fn fails_when_the_key_cannot_be_created() {
        let sandbox = Sandbox::new();
        let store = keystore(&sandbox, "STUB_EXIT=1");
        assert!(sandbox.spawning(|| store.ensure_key()).is_err());
    }

    #[test]
    fn fails_when_the_key_cannot_be_deleted() {
        let sandbox = Sandbox::new();
        let store = keystore(&sandbox, "STUB_EXIT=1");
        assert!(sandbox.spawning(|| store.delete_key()).is_err());
    }

    #[test]
    fn reports_a_key_the_store_holds() {
        let sandbox = Sandbox::new();
        let store = keystore(&sandbox, r#"STUB_LIST='[{"alias":"vault-test"}]'"#);
        assert!(sandbox.spawning(|| Store::has_key(&store)));
    }

    #[test]
    fn reports_no_key_when_the_store_holds_others() {
        let sandbox = Sandbox::new();
        let store = keystore(&sandbox, r#"STUB_LIST='[{"alias":"other"}]'"#);
        assert!(!sandbox.spawning(|| Store::has_key(&store)));
    }

    #[test]
    fn deletes_the_key_by_alias() {
        let sandbox = Sandbox::new();
        let store = keystore(&sandbox, "");

        let _ = sandbox.spawning(|| store.delete_key());

        assert_eq!(
            sandbox.read("calls").as_deref(),
            Some("delete vault-test\n")
        );
    }
}
