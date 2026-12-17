//! The platform's credential store, which derives the key the cache is sealed
//! under from a key that never leaves it.

#[cfg(windows)]
mod dpapi;
mod termux;

use crate::seal::Kek;

#[cfg(windows)]
pub use dpapi::Dpapi;
pub use termux::TermuxKeystore;

/// What the cache needs from a platform's credential store.
pub trait Store {
    /// The key-encryption key, or `None` when the store's key is missing or
    /// can't sign. Never creates the key: on a read, a missing key is a miss,
    /// not cause to mint one the cache was never sealed with.
    fn kek(&self) -> Option<Kek>;

    /// The key-encryption key, creating the store's key first when it
    /// doesn't exist yet, so everything sealed is sealed under a real one.
    ///
    /// # Errors
    ///
    /// When the key doesn't exist and can't be created, or exists and can't
    /// sign.
    fn ensure_kek(&self) -> Result<Kek, String>;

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

/// The store on an OS with none built yet: nothing derives a key, so every
/// read misses and every keep fails with the reason.
pub struct Unsupported;

impl Store for Unsupported {
    fn kek(&self) -> Option<Kek> {
        None
    }

    fn ensure_kek(&self) -> Result<Kek, String> {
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

        fn ensure_kek(&self) -> Result<Kek, String> {
            self.ensured.set(self.ensured.get() + 1);
            if !self.creatable {
                return Err("no key".into());
            }
            self.kek.ok_or_else(|| "could not sign".into())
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
