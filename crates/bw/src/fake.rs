//! Fakes for the tests of what drives a session: the store, the prompts and
//! bw, each recording what was asked of it.

use crate::bw::Cli;
use crate::prompt::{Prompts, Proof};
use crate::session::Session;
use dotfiles_vault::cache::Cache;
use dotfiles_vault::seal::Kek;
use dotfiles_vault::store::Store;
use gtbuchanan_test_utils::Sandbox;
use std::cell::{Cell, RefCell};

pub const NOW: u64 = 1_900_000_000;
pub const IDLE: u64 = 1000;

pub struct FakeStore {
    pub kek: Option<Kek>,
    pub creatable: bool,
    pub deletable: bool,
    pub deleted: Cell<bool>,
}

impl Store for FakeStore {
    fn kek(&self) -> Option<Kek> {
        self.kek
    }

    fn ensure_kek(&self) -> Result<Kek, String> {
        if !self.creatable {
            return Err("could not create the hardware key".into());
        }
        self.kek
            .ok_or_else(|| "could not sign with the hardware key".into())
    }

    fn delete_key(&self) -> Result<(), String> {
        if self.deletable {
            self.deleted.set(true);
            Ok(())
        } else {
            Err("could not delete the hardware key".into())
        }
    }

    fn has_key(&self) -> bool {
        self.kek.is_some()
    }
}

pub fn store(kek: Option<Kek>) -> FakeStore {
    FakeStore {
        kek,
        creatable: true,
        deletable: true,
        deleted: Cell::new(false),
    }
}

pub struct FakePrompts {
    pub touch: Result<(), String>,
    pub password: Result<Option<Proof>, String>,
    pub touches: Cell<u32>,
    pub passwords: Cell<u32>,
}

impl Prompts for FakePrompts {
    fn fingerprint(&self) -> Result<(), String> {
        self.touches.set(self.touches.get() + 1);
        self.touch.clone()
    }

    fn proof(&self) -> Result<Option<Proof>, String> {
        self.passwords.set(self.passwords.get() + 1);
        self.password.clone()
    }
}

pub fn prompts() -> FakePrompts {
    FakePrompts {
        touch: Ok(()),
        password: Ok(Some(Proof::Password("hunter2".into()))),
        touches: Cell::new(0),
        passwords: Cell::new(0),
    }
}

/// Records each call as `unlock <password>`, `accepts <key>`, `lock` or
/// `status`.
pub struct FakeBw {
    pub unlocked: Result<String, String>,
    pub accepts: bool,
    pub status: Option<String>,
    pub log: RefCell<Vec<String>>,
}

impl FakeBw {
    pub fn calls(&self) -> Vec<String> {
        self.log.borrow().clone()
    }

    pub fn unlocks(&self) -> usize {
        self.log
            .borrow()
            .iter()
            .filter(|call| call.starts_with("unlock "))
            .count()
    }

    fn record(&self, call: String) {
        self.log.borrow_mut().push(call);
    }
}

impl Cli for FakeBw {
    fn unlock(&self, proof: &Proof) -> Result<String, String> {
        self.record(match proof {
            Proof::Password(password) => format!("unlock {password}"),
            Proof::Desktop => "unlock desktop".into(),
        });
        self.unlocked.clone()
    }

    fn accepts(&self, key: &str) -> bool {
        self.record(format!("accepts {key}"));
        self.accepts
    }

    fn lock(&self) {
        self.record("lock".into());
    }

    fn status(&self) -> Option<String> {
        self.record("status".into());
        self.status.clone()
    }
}

pub fn bw() -> FakeBw {
    FakeBw {
        unlocked: Ok("KEY".into()),
        accepts: true,
        status: Some("locked".into()),
        log: RefCell::new(Vec::new()),
    }
}

/// A session over the fakes, caching under the sandbox's `state`.
pub fn session<'a>(
    sandbox: &Sandbox,
    store: &'a FakeStore,
    prompts: &'a FakePrompts,
    bw: &'a FakeBw,
    now: u64,
) -> Session<'a> {
    Session {
        cache: Cache {
            store,
            file: sandbox.root().join("state/session.json"),
            epoch_file: sandbox.root().join("state/epoch"),
            idle: IDLE,
            bound: vec!["bw-session".into()],
        },
        prompts,
        bw,
        now,
    }
}
