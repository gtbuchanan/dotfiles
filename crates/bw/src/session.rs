//! The Bitwarden session key, cached between runs.
//!
//! The Bitwarden CLI never persists the key that decrypts the vault: `bw
//! unlock` hands it back and expects the caller to carry it in `BW_SESSION`.
//! Kept in a plain file, it would leave the vault open to anything that reads
//! the filesystem, an offline copy of `/data` included. So it's sealed under
//! the hardware keystore's key, as the vault crate seals a resolved
//! credential, and every read of it asks for a fingerprint, so a cached
//! session is not silently usable by someone holding the unlocked phone.
//!
//! The cache's idle window stands in for the vault timeout bw lacks: past it
//! the vault is locked for real, and the master password is needed again.
//! The window is long, since a lapse destroys the session and a short one
//! would mean the master password nearly every time, leaving the fingerprint
//! almost nothing to gate. It slides as the vault crate's does: a read past
//! its halfway mark seals the session again with a later expiry.

use crate::bw::Cli;
use crate::prompt::Prompts;
use dotfiles_vault::cache::{Cache, expiry_of};
use std::io::Write;

/* bw has no `refresh`, so the cache stays in its first epoch. */
const EPOCH: &str = "";

const SIGN_FAILED: &str = "could not sign with the hardware key";

/// The cache, what it asks of the user, and the bw it unlocks.
pub struct Session<'a> {
    pub cache: Cache<'a>,
    pub prompts: &'a dyn Prompts,
    pub bw: &'a dyn Cli,
    /// Seconds since the Unix epoch.
    pub now: u64,
}

impl Session<'_> {
    /// The session key.
    ///
    /// # Errors
    ///
    /// Why the vault didn't unlock.
    pub fn key(&self, err: &mut dyn Write) -> Result<String, String> {
        if !self.cache.file.exists() {
            return self.unlock(err);
        }
        /* Checked before the fingerprint, so a dead session costs no touch.
         * The expiry read here is unauthenticated; opening the seal
         * authenticates it. A file with no expiry holds no seal at all. */
        match expiry_of(&self.cache.file) {
            0 => return self.reunlock(err),
            expiry if self.now >= expiry => {
                self.lock();
                let _ = writeln!(err, "bw: idle timeout reached, vault locked");
                return self.unlock(err);
            }
            _ => {}
        }
        self.prompts.fingerprint()?;
        if let Some(key) = self
            .cache
            .read(self.now, EPOCH)
            .filter(|key| !key.is_empty())
        {
            return Ok(key);
        }
        /* The read misses without discarding when the key can't be derived:
         * a keystore that fails to sign may answer next time, and the cache
         * would still open then. */
        self.cache.store.kek().ok_or(SIGN_FAILED)?;
        self.reunlock(err)
    }

    fn reunlock(&self, err: &mut dyn Write) -> Result<String, String> {
        self.cache.discard();
        let _ = writeln!(err, "bw: cache unreadable, re-unlocking");
        self.unlock(err)
    }

    /// Succeeds when the vault accepts the session key.
    ///
    /// # Errors
    ///
    /// When there is no session, or the vault rejects it.
    pub fn check(&self, err: &mut dyn Write) -> Result<(), String> {
        let key = self.key(err)?;
        if self.bw.accepts(&key) {
            Ok(())
        } else {
            Err("session key is not valid".into())
        }
    }

    /// Locks the vault and drops the cache.
    pub fn lock(&self) {
        self.bw.lock();
        self.cache.discard();
    }

    /// Locks, then deletes the hardware key, so no surviving copy of the
    /// cache ever opens again.
    ///
    /// # Errors
    ///
    /// When the key exists and can't be deleted.
    pub fn reset(&self) -> Result<(), String> {
        self.lock();
        self.cache.store.delete_key()
    }

    /// The vault's state, whether the hardware key exists, and what's left
    /// of the cache's window, asking neither for a fingerprint nor for the
    /// vault.
    #[must_use]
    pub fn status(&self) -> String {
        let vault = self.bw.status().unwrap_or_else(|| "unknown".into());
        let key = if self.cache.store.has_key() {
            "present"
        } else {
            "absent"
        };
        let cache = if self.cache.file.exists() {
            match expiry_of(&self.cache.file) {
                0 => "unreadable".into(),
                expiry if expiry > self.now => {
                    format!("valid, expires in {}s", expiry - self.now)
                }
                _ => "expired".into(),
            }
        } else {
            "empty".into()
        };
        format!("vault:     {vault}\nkey alias: {key}\ncache:     {cache}\n")
    }

    /* The key is derived before the password is asked for, so a keystore
     * that can't sign fails before the user spends a password on a session
     * that can't be cached. termux-keystore reports a failed sign by
     * printing nothing, and the store refuses that rather than seal under a
     * key anyone can compute. */
    fn unlock(&self, err: &mut dyn Write) -> Result<String, String> {
        self.cache.store.ensure_key()?;
        self.cache.store.kek().ok_or(SIGN_FAILED)?;
        let password = self.prompts.master_password()?.ok_or("unlock cancelled")?;
        let key = self.bw.unlock(&password)?;
        /* The vault is unlocked either way; a cache that can't be written
         * costs the next call another password, not this one its session. */
        if let Err(problem) = self.cache.keep(&key, EPOCH, self.now) {
            let _ = writeln!(err, "bw: could not cache the session: {problem}");
        }
        Ok(key)
    }
}

#[cfg(test)]
mod tests {
    use crate::fake::{FakeBw, FakePrompts, FakeStore, IDLE, NOW, bw, prompts, session, store};
    use dotfiles_test_utils::Sandbox;

    fn key(session: &crate::session::Session) -> Result<String, String> {
        session.key(&mut std::io::sink())
    }

    /* Fills the cache by unlocking once, through a session of its own. */
    fn warm(sandbox: &Sandbox, store: &FakeStore) {
        let (prompts, bw) = (prompts(), bw());
        key(&session(sandbox, store, &prompts, &bw, NOW)).unwrap();
    }

    fn warmed() -> (Sandbox, FakeStore) {
        let sandbox = Sandbox::new();
        let store = store(Some([1; 32]));
        warm(&sandbox, &store);
        (sandbox, store)
    }

    /* A cache file that holds no seal, as a truncated write leaves. */
    fn unreadable(sandbox: &Sandbox) {
        let file = sandbox.root().join("state/session.json");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, "truncated").unwrap();
    }

    #[test]
    fn unlocks_with_the_master_password_when_nothing_is_cached() {
        let sandbox = Sandbox::new();
        let (store, prompts, bw) = (store(Some([1; 32])), prompts(), bw());

        let key = key(&session(&sandbox, &store, &prompts, &bw, NOW));

        assert_eq!(
            (key, bw.calls()),
            (Ok("KEY".into()), vec!["unlock hunter2".into()])
        );
    }

    #[test]
    fn asks_for_no_fingerprint_when_nothing_is_cached() {
        let sandbox = Sandbox::new();
        let (store, prompts, bw) = (store(Some([1; 32])), prompts(), bw());

        let _ = key(&session(&sandbox, &store, &prompts, &bw, NOW));

        assert_eq!(prompts.touches.get(), 0);
    }

    #[test]
    fn serves_the_cached_session_without_unlocking() {
        let (sandbox, store) = warmed();
        let (prompts, bw) = (prompts(), bw());

        let key = key(&session(&sandbox, &store, &prompts, &bw, NOW + 1));

        assert_eq!((key, bw.unlocks()), (Ok("KEY".into()), 0));
    }

    #[test]
    fn asks_for_a_fingerprint_before_serving_the_cached_session() {
        let (sandbox, store) = warmed();
        let (prompts, bw) = (prompts(), bw());

        let _ = key(&session(&sandbox, &store, &prompts, &bw, NOW + 1));

        assert_eq!(prompts.touches.get(), 1);
    }

    #[test]
    fn refuses_the_cached_session_without_a_fingerprint() {
        let (sandbox, store) = warmed();
        let prompts = FakePrompts {
            touch: Err("fingerprint authentication failed".into()),
            ..prompts()
        };

        let key = key(&session(&sandbox, &store, &prompts, &bw(), NOW + 1));

        assert!(key.is_err(), "{key:?}");
    }

    #[test]
    fn asks_for_no_password_when_the_fingerprint_fails() {
        /* A failed touch is a refusal, not a cue to ask for the password. */
        let (sandbox, store) = warmed();
        let prompts = FakePrompts {
            touch: Err("fingerprint authentication failed".into()),
            ..prompts()
        };

        let _ = key(&session(&sandbox, &store, &prompts, &bw(), NOW + 1));

        assert_eq!(prompts.passwords.get(), 0);
    }

    #[test]
    fn never_writes_the_session_in_the_clear() {
        let sandbox = Sandbox::new();
        let (store, prompts) = (store(Some([1; 32])), prompts());
        let bw = FakeBw {
            unlocked: Ok("s3ss10n-k3y".into()),
            ..bw()
        };

        key(&session(&sandbox, &store, &prompts, &bw, NOW)).unwrap();

        let cached = sandbox.read("state/session.json").unwrap();
        assert!(!cached.contains("s3ss10n-k3y"), "{cached}");
    }

    #[test]
    fn fails_when_the_unlock_is_cancelled() {
        let sandbox = Sandbox::new();
        let (store, bw) = (store(Some([1; 32])), bw());
        let prompts = FakePrompts {
            password: Ok(None),
            ..prompts()
        };

        let key = key(&session(&sandbox, &store, &prompts, &bw, NOW));

        assert_eq!((key.is_err(), bw.unlocks()), (true, 0));
    }

    #[test]
    fn fails_with_the_reason_the_password_cannot_be_asked() {
        let sandbox = Sandbox::new();
        let (store, bw) = (store(Some([1; 32])), bw());
        let prompts = FakePrompts {
            password: Err("no dialog".into()),
            ..prompts()
        };

        let key = key(&session(&sandbox, &store, &prompts, &bw, NOW));

        assert_eq!(key, Err("no dialog".into()));
    }

    #[test]
    fn fails_when_bw_does_not_unlock() {
        let sandbox = Sandbox::new();
        let (store, prompts) = (store(Some([1; 32])), prompts());
        let bw = FakeBw {
            unlocked: Err("unlock failed".into()),
            ..bw()
        };

        let key = key(&session(&sandbox, &store, &prompts, &bw, NOW));

        assert!(key.is_err(), "{key:?}");
    }

    #[test]
    fn caches_nothing_from_a_failed_unlock() {
        let sandbox = Sandbox::new();
        let (store, prompts) = (store(Some([1; 32])), prompts());
        let bw = FakeBw {
            unlocked: Err("unlock failed".into()),
            ..bw()
        };

        let _ = key(&session(&sandbox, &store, &prompts, &bw, NOW));

        assert!(!sandbox.exists("state/session.json"));
    }

    #[test]
    fn fails_before_asking_for_the_password_when_the_key_cannot_sign() {
        /* termux-keystore reports a failed sign by printing nothing, so a
         * session sealed then would be bound to nothing. Asking for the
         * password first would spend it on a vault that can't be cached. */
        let sandbox = Sandbox::new();
        let (store, prompts) = (store(None), prompts());

        let key = key(&session(&sandbox, &store, &prompts, &bw(), NOW));

        assert_eq!((key.is_err(), prompts.passwords.get()), (true, 0));
    }

    #[test]
    fn fails_before_asking_for_the_password_when_the_key_cannot_be_created() {
        let sandbox = Sandbox::new();
        let store = FakeStore {
            creatable: false,
            ..store(Some([1; 32]))
        };
        let prompts = prompts();

        let key = key(&session(&sandbox, &store, &prompts, &bw(), NOW));

        assert_eq!((key.is_err(), prompts.passwords.get()), (true, 0));
    }

    #[test]
    fn locks_the_vault_once_the_window_lapses() {
        /* bw has no vault timeout of its own: the lapsed window is the one
         * that locks it. */
        let (sandbox, store) = warmed();
        let (prompts, bw) = (prompts(), bw());

        let _ = key(&session(&sandbox, &store, &prompts, &bw, NOW + IDLE));

        assert_eq!(bw.calls().first().map(String::as_str), Some("lock"));
    }

    #[test]
    fn unlocks_again_once_the_window_lapses() {
        let (sandbox, store) = warmed();
        let (prompts, bw) = (prompts(), bw());

        let key = key(&session(&sandbox, &store, &prompts, &bw, NOW + IDLE));

        assert_eq!((key, bw.unlocks()), (Ok("KEY".into()), 1));
    }

    #[test]
    fn asks_for_no_fingerprint_once_the_window_lapses() {
        let (sandbox, store) = warmed();
        let prompts = prompts();

        let _ = key(&session(&sandbox, &store, &prompts, &bw(), NOW + IDLE));

        assert_eq!(prompts.touches.get(), 0);
    }

    #[test]
    fn unlocks_again_when_the_cache_does_not_open() {
        let sandbox = Sandbox::new();
        warm(&sandbox, &store(Some([1; 32])));
        let (store, prompts, bw) = (store(Some([2; 32])), prompts(), bw());

        let key = key(&session(&sandbox, &store, &prompts, &bw, NOW + 1));

        assert_eq!((key, bw.unlocks()), (Ok("KEY".into()), 1));
    }

    /* A sign that fails is a keystore that may answer next time, not a
     * cache that won't open. */
    #[test]
    fn keeps_the_cache_when_the_key_cannot_sign() {
        let (sandbox, _) = warmed();
        let (store, prompts, bw) = (store(None), prompts(), bw());

        let _ = key(&session(&sandbox, &store, &prompts, &bw, NOW + 1));

        assert!(sandbox.exists("state/session.json"));
    }

    #[test]
    fn unlocks_again_when_the_cache_is_unreadable() {
        let sandbox = Sandbox::new();
        unreadable(&sandbox);
        let (store, prompts, bw) = (store(Some([1; 32])), prompts(), bw());

        let key = key(&session(&sandbox, &store, &prompts, &bw, NOW));

        assert_eq!((key, bw.unlocks()), (Ok("KEY".into()), 1));
    }

    /* An unreadable cache has no expiry to have reached. */
    #[test]
    fn does_not_lock_the_vault_when_the_cache_is_unreadable() {
        let sandbox = Sandbox::new();
        unreadable(&sandbox);
        let (store, prompts, bw) = (store(Some([1; 32])), prompts(), bw());

        let _ = key(&session(&sandbox, &store, &prompts, &bw, NOW));

        assert!(!bw.calls().contains(&"lock".into()), "{:?}", bw.calls());
    }

    #[test]
    fn passes_the_check_when_the_vault_accepts_the_session() {
        let sandbox = Sandbox::new();
        let (store, prompts, bw) = (store(Some([1; 32])), prompts(), bw());
        let session = session(&sandbox, &store, &prompts, &bw, NOW);

        assert_eq!(session.check(&mut std::io::sink()), Ok(()));
    }

    #[test]
    fn checks_the_session_with_the_vault() {
        let sandbox = Sandbox::new();
        let (store, prompts, bw) = (store(Some([1; 32])), prompts(), bw());
        let session = session(&sandbox, &store, &prompts, &bw, NOW);

        let _ = session.check(&mut std::io::sink());

        assert!(
            bw.calls().contains(&"accepts KEY".into()),
            "{:?}",
            bw.calls()
        );
    }

    #[test]
    fn fails_the_check_when_the_vault_rejects_the_session() {
        let sandbox = Sandbox::new();
        let (store, prompts) = (store(Some([1; 32])), prompts());
        let bw = FakeBw {
            accepts: false,
            ..bw()
        };
        let session = session(&sandbox, &store, &prompts, &bw, NOW);

        assert!(session.check(&mut std::io::sink()).is_err());
    }

    #[test]
    fn fails_the_check_without_a_session() {
        let sandbox = Sandbox::new();
        let store = store(Some([1; 32]));
        let prompts = FakePrompts {
            password: Ok(None),
            ..prompts()
        };
        let bw = bw();
        let session = session(&sandbox, &store, &prompts, &bw, NOW);

        assert!(session.check(&mut std::io::sink()).is_err());
    }

    #[test]
    fn locks_the_vault_on_lock() {
        let sandbox = Sandbox::new();
        let (store, prompts, bw) = (store(Some([1; 32])), prompts(), bw());

        session(&sandbox, &store, &prompts, &bw, NOW).lock();

        assert_eq!(bw.calls(), ["lock"]);
    }

    #[test]
    fn drops_the_cache_on_lock() {
        let (sandbox, store) = warmed();
        let prompts = prompts();

        session(&sandbox, &store, &prompts, &bw(), NOW).lock();

        assert!(!sandbox.exists("state/session.json"));
    }

    #[test]
    fn deletes_the_hardware_key_on_reset() {
        let sandbox = Sandbox::new();
        let (store, prompts) = (store(Some([1; 32])), prompts());

        let reset = session(&sandbox, &store, &prompts, &bw(), NOW).reset();

        assert_eq!((reset, store.deleted.get()), (Ok(()), true));
    }

    #[test]
    fn drops_the_cache_on_reset() {
        let (sandbox, store) = warmed();
        let prompts = prompts();

        let _ = session(&sandbox, &store, &prompts, &bw(), NOW).reset();

        assert!(!sandbox.exists("state/session.json"));
    }

    #[test]
    fn fails_the_reset_when_the_key_cannot_be_deleted() {
        let sandbox = Sandbox::new();
        let store = FakeStore {
            deletable: false,
            ..store(Some([1; 32]))
        };
        let prompts = prompts();

        assert!(
            session(&sandbox, &store, &prompts, &bw(), NOW)
                .reset()
                .is_err()
        );
    }

    #[test]
    fn reports_the_time_left_on_a_cached_session() {
        let (sandbox, store) = warmed();
        let prompts = prompts();

        assert_eq!(
            session(&sandbox, &store, &prompts, &bw(), NOW + 100).status(),
            "vault:     locked\nkey alias: present\ncache:     valid, expires in 900s\n"
        );
    }

    #[test]
    fn reports_a_lapsed_cache() {
        let (sandbox, store) = warmed();
        let prompts = prompts();

        assert!(
            session(&sandbox, &store, &prompts, &bw(), NOW + IDLE)
                .status()
                .ends_with("cache:     expired\n")
        );
    }

    #[test]
    fn reports_an_unreadable_cache() {
        let sandbox = Sandbox::new();
        unreadable(&sandbox);
        let (store, prompts) = (store(Some([1; 32])), prompts());

        assert!(
            session(&sandbox, &store, &prompts, &bw(), NOW)
                .status()
                .ends_with("cache:     unreadable\n")
        );
    }

    #[test]
    fn reports_an_empty_cache_and_a_missing_key() {
        let sandbox = Sandbox::new();
        let (store, prompts) = (store(None), prompts());
        let bw = FakeBw {
            status: None,
            ..bw()
        };

        assert_eq!(
            session(&sandbox, &store, &prompts, &bw, NOW).status(),
            "vault:     unknown\nkey alias: absent\ncache:     empty\n"
        );
    }

    #[test]
    fn reports_the_status_without_a_fingerprint() {
        let (sandbox, store) = warmed();
        let prompts = prompts();

        let _ = session(&sandbox, &store, &prompts, &bw(), NOW + 1).status();

        assert_eq!(prompts.touches.get(), 0);
    }
}
