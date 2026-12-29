//! Windows' DPAPI.

use super::Store;
use crate::seal::Kek;
use std::path::PathBuf;

/// Windows' DPAPI, which protects data for the signed-in user rather than
/// holding a key. The KEK is 32 random bytes kept in `file`, protected with
/// `context` as the entropy, so the cache is inert to another user or on
/// another machine.
pub struct Dpapi {
    pub file: PathBuf,
    pub context: String,
}

impl Store for Dpapi {
    /* A blob that won't unprotect, from another user or machine or under
     * another context, and one that opens to anything but a whole key are
     * all a miss. */
    fn kek(&self) -> Option<Kek> {
        self.open(&std::fs::read(&self.file).ok()?).ok()
    }

    /* Only a missing file is cause to create one. A key that won't open may
     * open later, as one does once the user's master key loads, and
     * replacing it would orphan every cache sealed under it; one that never
     * will is `reset`'s to remove. */
    fn ensure_kek(&self) -> Result<Kek, String> {
        match std::fs::read(&self.file) {
            Ok(blob) => self.open(&blob),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => self.create(),
            Err(error) => Err(format!("could not read the key: {error}")),
        }
    }

    fn delete_key(&self) -> Result<(), String> {
        match std::fs::remove_file(&self.file) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                Err(format!("could not delete the key: {error}"))
            }
            _ => Ok(()),
        }
    }

    fn has_key(&self) -> bool {
        self.file.exists()
    }
}

impl Dpapi {
    fn open(&self, blob: &[u8]) -> Result<Kek, String> {
        ffi::unprotect(blob, self.context.as_bytes())
            .and_then(|plain| plain.try_into().ok())
            .ok_or_else(|| {
                format!(
                    "could not unprotect the key at {}; reset replaces it",
                    self.file.display()
                )
            })
    }

    /* Two processes that both found no key both get here. The file is
     * created only if still absent, so the second learns it lost and takes
     * the first's key rather than replacing it under the first's caches. */
    fn create(&self) -> Result<Kek, String> {
        let mut kek = Kek::default();
        getrandom::fill(&mut kek).map_err(|error| error.to_string())?;
        let blob = ffi::protect(&kek, self.context.as_bytes())
            .ok_or("could not protect the key with DPAPI")?;
        if let Some(dir) = self.file.parent() {
            std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
        }
        match dotfiles_fs::create(&self.file, &blob) {
            Ok(()) => Ok(kek),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                let theirs = std::fs::read(&self.file)
                    .map_err(|error| format!("could not read the key: {error}"))?;
                self.open(&theirs)
            }
            Err(error) => Err(format!("could not write the key: {error}")),
        }
    }
}

/// `CryptProtectData` and `CryptUnprotectData` for the current user, with
/// UI forbidden, since nothing here can answer a prompt.
mod ffi {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    };

    pub fn protect(plain: &[u8], entropy: &[u8]) -> Option<Vec<u8>> {
        transform(plain, entropy, |input, entropy, output| {
            /* SAFETY: every pointer is to a live blob or null, as the API
             * documents for its optional arguments. */
            unsafe {
                CryptProtectData(
                    input,
                    std::ptr::null(),
                    entropy,
                    std::ptr::null(),
                    std::ptr::null(),
                    CRYPTPROTECT_UI_FORBIDDEN,
                    output,
                )
            }
        })
    }

    pub fn unprotect(blob: &[u8], entropy: &[u8]) -> Option<Vec<u8>> {
        transform(blob, entropy, |input, entropy, output| {
            /* SAFETY: as in `protect`. */
            unsafe {
                CryptUnprotectData(
                    input,
                    std::ptr::null_mut(),
                    entropy,
                    std::ptr::null(),
                    std::ptr::null(),
                    CRYPTPROTECT_UI_FORBIDDEN,
                    output,
                )
            }
        })
    }

    /* Both calls take an input and an entropy blob and fill an output blob
     * the system allocated, which is copied out and then freed. */
    fn transform(
        input: &[u8],
        entropy: &[u8],
        call: impl FnOnce(
            *const CRYPT_INTEGER_BLOB,
            *const CRYPT_INTEGER_BLOB,
            *mut CRYPT_INTEGER_BLOB,
        ) -> i32,
    ) -> Option<Vec<u8>> {
        let input = blob(input)?;
        let entropy = blob(entropy)?;
        let mut output = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: std::ptr::null_mut(),
        };
        if call(&raw const input, &raw const entropy, &raw mut output) == 0 {
            return None;
        }
        /* SAFETY: on success the output points at `cbData` bytes the system
         * allocated with LocalAlloc, which nothing else holds. */
        let bytes = unsafe {
            let bytes = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
            LocalFree(output.pbData.cast());
            bytes
        };
        Some(bytes)
    }

    /* The API takes a mutable pointer but only reads an input blob. */
    fn blob(bytes: &[u8]) -> Option<CRYPT_INTEGER_BLOB> {
        Some(CRYPT_INTEGER_BLOB {
            cbData: u32::try_from(bytes.len()).ok()?,
            pbData: bytes.as_ptr().cast_mut(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Dpapi, Store};
    use gtbuchanan_test_utils::Sandbox;

    fn dpapi(sandbox: &Sandbox, context: &str) -> Dpapi {
        Dpapi {
            file: sandbox.root().join("hass/kek.dpapi"),
            context: context.into(),
        }
    }

    /* A key file that exists but won't unprotect, as one copied from
     * another user or machine would be. */
    fn foreign_key(store: &Dpapi) {
        std::fs::create_dir_all(store.file.parent().unwrap()).unwrap();
        std::fs::write(&store.file, b"not a dpapi blob").unwrap();
    }

    #[test]
    fn has_no_kek_before_the_key_is_created() {
        let sandbox = Sandbox::new();
        assert_eq!(dpapi(&sandbox, "vault-test/v1").kek(), None);
    }

    #[test]
    fn derives_the_kek_it_ensured() {
        let sandbox = Sandbox::new();
        let store = dpapi(&sandbox, "vault-test/v1");
        let ensured = store.ensure_kek().unwrap();
        assert_eq!(store.kek(), Some(ensured));
    }

    #[test]
    fn derives_the_same_kek_on_every_read() {
        let sandbox = Sandbox::new();
        let store = dpapi(&sandbox, "vault-test/v1");
        store.ensure_kek().unwrap();
        assert_eq!(
            store.kek().unwrap(),
            dpapi(&sandbox, "vault-test/v1").kek().unwrap()
        );
    }

    #[test]
    fn leaves_an_existing_key_alone() {
        let sandbox = Sandbox::new();
        let store = dpapi(&sandbox, "vault-test/v1");
        let first = store.ensure_kek().unwrap();

        assert_eq!(store.ensure_kek(), Ok(first));
    }

    #[test]
    fn keeps_the_kek_protected_at_rest() {
        let sandbox = Sandbox::new();
        let store = dpapi(&sandbox, "vault-test/v1");
        let kek = store.ensure_kek().unwrap();

        let at_rest = std::fs::read(&store.file).unwrap();

        assert!(!at_rest.windows(kek.len()).any(|bytes| bytes == kek));
    }

    #[test]
    fn has_no_kek_under_another_context() {
        /* The context is the DPAPI entropy, so a key protected for one
         * profile never opens as another's. */
        let sandbox = Sandbox::new();
        let store = dpapi(&sandbox, "vault-test/v1");
        store.ensure_kek().unwrap();
        assert!(store.kek().is_some(), "the key opens under its own context");

        assert_eq!(dpapi(&sandbox, "vault-other/v1").kek(), None);
    }

    #[test]
    fn fails_when_the_key_does_not_unprotect() {
        let sandbox = Sandbox::new();
        let store = dpapi(&sandbox, "vault-test/v1");
        foreign_key(&store);

        assert!(store.ensure_kek().is_err());
    }

    #[test]
    fn leaves_a_key_that_does_not_unprotect_in_place() {
        /* An unprotect can fail and later succeed, as while the user's
         * master key isn't loaded, so one failure is no reason to replace
         * the key: every cache sealed under it would stop opening. */
        let sandbox = Sandbox::new();
        let store = dpapi(&sandbox, "vault-test/v1");
        foreign_key(&store);

        let _ = store.ensure_kek();

        assert_eq!(
            std::fs::read(&store.file).unwrap(),
            b"not a dpapi blob".to_vec()
        );
    }

    #[test]
    fn takes_the_key_another_process_created_first() {
        /* Two processes that both find no key both create one; whichever
         * writes second takes the first's rather than replacing it. */
        let sandbox = Sandbox::new();
        let store = dpapi(&sandbox, "vault-test/v1");
        let first = store.ensure_kek().unwrap();

        assert_eq!(store.create(), Ok(first));
    }

    #[test]
    fn reports_a_key_once_created() {
        let sandbox = Sandbox::new();
        let store = dpapi(&sandbox, "vault-test/v1");
        store.ensure_kek().unwrap();
        assert!(store.has_key());
    }

    #[test]
    fn reports_no_key_before_one_is_created() {
        let sandbox = Sandbox::new();
        assert!(!dpapi(&sandbox, "vault-test/v1").has_key());
    }

    #[test]
    fn deletes_the_key() {
        let sandbox = Sandbox::new();
        let store = dpapi(&sandbox, "vault-test/v1");
        store.ensure_kek().unwrap();

        store.delete_key().unwrap();

        assert!(!store.file.exists());
    }

    #[test]
    fn deletes_a_key_that_was_never_created() {
        let sandbox = Sandbox::new();
        assert_eq!(dpapi(&sandbox, "vault-test/v1").delete_key(), Ok(()));
    }
}
