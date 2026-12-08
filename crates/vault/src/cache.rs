//! A resolved credential kept between runs, sealed under the store's key.
//!
//! The window slides: a read past its halfway mark seals the value again with
//! a later expiry, so a service queried through a session pays for the first
//! resolve alone. A refresh bumps the epoch, which every seal binds, so a
//! resolve already in flight when it lands writes a cache no later read will
//! open. That moves the check to read time, where it's atomic, with no lock
//! held across the vault call.

use crate::instance::Instance;
use crate::profile::Profile;
use crate::seal;
use crate::store::Store;
use std::path::{Path, PathBuf};

/// One profile and instance's cache file, and what its seal binds.
pub struct Cache<'s> {
    pub store: &'s dyn Store,
    pub file: PathBuf,
    /// The generation `refresh` bumps, shared by every cache of the profile.
    pub epoch_file: PathBuf,
    /// The sliding idle window, in seconds.
    pub idle: u64,
    /// What the seal binds besides the expiry and the epoch, so a cache filled
    /// for one vault item is never served for another.
    pub bound: Vec<String>,
}

/// What became of a value the cache was asked to keep.
#[derive(Debug, PartialEq, Eq)]
pub enum Kept {
    Stored,
    /// A refresh landed while the value was being resolved, so keeping it
    /// would restore what the refresh discarded.
    Superseded,
}

impl<'s> Cache<'s> {
    /// The cache for `profile`'s `instance` under `state`, in the profile's
    /// own directory, binding the profile, its search and the instance so
    /// a cache never answers for another.
    #[must_use]
    pub fn for_instance(
        store: &'s dyn Store,
        state: &Path,
        profile: &Profile,
        instance: &Instance,
        idle: u64,
    ) -> Self {
        let dir = state.join(profile.name);
        Self {
            store,
            file: dir.join(instance.file_name()),
            epoch_file: dir.join("epoch"),
            idle,
            bound: vec![
                profile.name.into(),
                profile.query.clone(),
                instance.bound().into(),
            ],
        }
    }
}

impl Cache<'_> {
    /// The value cached under `epoch` at `now`, or `None` on a miss. A lapsed
    /// window and a cache that won't open discard the file; a key the store
    /// can't derive leaves it.
    #[must_use]
    pub fn read(&self, now: u64, epoch: &str) -> Option<String> {
        let sealed = std::fs::read_to_string(&self.file).ok()?;
        let expiry = seal::expiry(&sealed);
        if now >= expiry {
            self.discard();
            return None;
        }
        /* A key the store can't derive this time is a miss, not a reason to
         * drop a cache that would still open. */
        let kek = self.store.kek()?;
        let value = seal::open(&kek, &self.bound_with(epoch), &sealed)
            .and_then(|plain| String::from_utf8(plain).ok());
        let Some(value) = value else {
            self.discard();
            return None;
        };
        /* A failed reseal costs only the slide; the value is still good. */
        if expiry - now < self.idle / 2 {
            let _ = self.keep(&value, epoch, now);
        }
        Some(value)
    }

    /// Seals `value` under `epoch` with an expiry one window past `now`.
    ///
    /// # Errors
    ///
    /// When the store's key can't be created or can't sign, or the cache
    /// can't be written.
    pub fn keep(&self, value: &str, epoch: &str, now: u64) -> Result<Kept, String> {
        if self.epoch() != epoch {
            return Ok(Kept::Superseded);
        }
        self.store.ensure_key()?;
        let kek = self
            .store
            .kek()
            .ok_or("could not sign with the hardware key")?;
        let sealed = seal::seal(
            &kek,
            now + self.idle,
            &self.bound_with(epoch),
            value.as_bytes(),
        )
        .map_err(|error| error.to_string())?;
        write_private(&self.file, &sealed).map_err(|error| error.to_string())?;
        Ok(Kept::Stored)
    }

    pub fn discard(&self) {
        let _ = std::fs::remove_file(&self.file);
    }

    /// The current generation, empty before the first refresh.
    #[must_use]
    pub fn epoch(&self) -> String {
        std::fs::read_to_string(&self.epoch_file).unwrap_or_default()
    }

    /// Moves to a new generation, so every cache sealed under the old one
    /// stops opening.
    ///
    /// # Errors
    ///
    /// When the epoch file can't be written, or the system can't supply a
    /// random value.
    pub fn bump_epoch(&self, now: u64) -> Result<(), String> {
        let nonce = getrandom::u64().map_err(|error| error.to_string())?;
        write_private(&self.epoch_file, &format!("{now}-{nonce:016x}"))
            .map_err(|error| error.to_string())
    }

    fn bound_with<'a>(&'a self, epoch: &'a str) -> Vec<&'a str> {
        self.bound
            .iter()
            .map(String::as_str)
            .chain(std::iter::once(epoch))
            .collect()
    }
}

/// Every cache file in a profile's `dir`, with its instance, in order.
#[must_use]
pub fn files(dir: &Path) -> Vec<(Instance, PathBuf)> {
    let mut files: Vec<(Instance, PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let instance = Instance::from_file_name(entry.file_name().to_str()?)?;
            Some((instance, entry.path()))
        })
        .collect();
    files.sort();
    files
}

/// The expiry the cache at `path` claims, unauthenticated, or 0 when there's
/// none, so `status` answers without the store or the vault.
#[must_use]
pub fn expiry_of(path: &Path) -> u64 {
    std::fs::read_to_string(path).map_or(0, |sealed| seal::expiry(&sealed))
}

/* Through a private temporary file renamed into place, so a reader never sees
 * a half-written file or one anyone else can read. `create_new` refuses a
 * temporary file planted ahead of time. */
fn write_private(path: &Path, contents: &str) -> std::io::Result<()> {
    use std::io::Write;
    let directory = path.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(directory)?;
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(format!(".{}.tmp", std::process::id()));
    let temporary = PathBuf::from(temporary);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        std::fs::set_permissions(directory, std::fs::Permissions::from_mode(0o700))?;
        options.mode(0o600);
    }
    let written = options
        .open(&temporary)
        .and_then(|mut file| file.write_all(contents.as_bytes()))
        .and_then(|()| std::fs::rename(&temporary, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    written
}

#[cfg(test)]
mod tests {
    use super::{Cache, Kept, expiry_of, files};
    use crate::instance::Instance;
    use crate::store::fake::{FakeStore, store};
    use dotfiles_test_utils::Sandbox;

    const NOW: u64 = 1_900_000_000;
    const IDLE: u64 = 1000;

    fn cache<'s>(sandbox: &Sandbox, store: &'s FakeStore, instance: &str) -> Cache<'s> {
        Cache {
            store,
            file: sandbox.root().join(format!("state/cache-{instance}.json")),
            epoch_file: sandbox.root().join("state/epoch"),
            idle: IDLE,
            bound: vec!["hass".into(), instance.into()],
        }
    }

    #[test]
    fn misses_without_a_cache() {
        let sandbox = Sandbox::new();
        let store = store(Some([1; 32]));
        assert_eq!(cache(&sandbox, &store, "home").read(NOW, ""), None);
    }

    #[test]
    fn reads_back_what_it_kept() {
        let sandbox = Sandbox::new();
        let store = store(Some([1; 32]));
        let cache = cache(&sandbox, &store, "home");

        assert_eq!(cache.keep("pair", "", NOW), Ok(Kept::Stored));

        assert_eq!(cache.read(NOW + 1, "").as_deref(), Some("pair"));
    }

    #[test]
    fn misses_once_the_window_lapses() {
        let sandbox = Sandbox::new();
        let store = store(Some([1; 32]));
        let cache = cache(&sandbox, &store, "home");
        cache.keep("pair", "", NOW).unwrap();

        assert_eq!(cache.read(NOW + IDLE, ""), None);
    }

    #[test]
    fn discards_a_lapsed_cache() {
        let sandbox = Sandbox::new();
        let store = store(Some([1; 32]));
        let cache = cache(&sandbox, &store, "home");
        cache.keep("pair", "", NOW).unwrap();

        let _ = cache.read(NOW + IDLE, "");

        assert!(!cache.file.exists());
    }

    #[test]
    fn misses_when_the_key_cannot_be_derived() {
        let sandbox = Sandbox::new();
        let sealing = store(Some([1; 32]));
        cache(&sandbox, &sealing, "home")
            .keep("pair", "", NOW)
            .unwrap();
        let reading = store(None);

        assert_eq!(cache(&sandbox, &reading, "home").read(NOW + 1, ""), None);
    }

    #[test]
    fn keeps_the_cache_when_the_key_cannot_be_derived() {
        /* A store that fails to answer once, such as Termux:API timing out,
         * is no reason to throw away a cache that still opens. */
        let sandbox = Sandbox::new();
        let sealing = store(Some([1; 32]));
        cache(&sandbox, &sealing, "home")
            .keep("pair", "", NOW)
            .unwrap();
        let reading = store(None);
        let cache = cache(&sandbox, &reading, "home");

        let _ = cache.read(NOW + 1, "");

        assert!(cache.file.exists());
    }

    #[test]
    fn discards_a_cache_that_does_not_open() {
        let sandbox = Sandbox::new();
        let sealing = store(Some([1; 32]));
        cache(&sandbox, &sealing, "home")
            .keep("pair", "", NOW)
            .unwrap();
        let reading = store(Some([2; 32]));
        let cache = cache(&sandbox, &reading, "home");

        assert_eq!(cache.read(NOW + 1, ""), None);
        assert!(!cache.file.exists());
    }

    #[test]
    fn misses_under_another_epoch() {
        let sandbox = Sandbox::new();
        let store = store(Some([1; 32]));
        let cache = cache(&sandbox, &store, "home");
        assert_eq!(cache.keep("pair", "", NOW), Ok(Kept::Stored));

        assert_eq!(cache.read(NOW + 1, "later"), None);
    }

    #[test]
    fn never_serves_one_instances_cache_for_another() {
        let sandbox = Sandbox::new();
        let store = store(Some([1; 32]));
        cache(&sandbox, &store, "home")
            .keep("pair", "", NOW)
            .unwrap();
        let other = cache(&sandbox, &store, "parents");
        std::fs::copy(sandbox.root().join("state/cache-home.json"), &other.file).unwrap();

        assert_eq!(other.read(NOW + 1, ""), None);
    }

    #[test]
    fn keeps_nothing_when_a_refresh_landed_meanwhile() {
        let sandbox = Sandbox::new();
        let store = store(Some([1; 32]));
        let cache = cache(&sandbox, &store, "home");
        let epoch = cache.epoch();
        cache.bump_epoch(NOW).unwrap();

        assert_eq!(cache.keep("pair", &epoch, NOW), Ok(Kept::Superseded));
        assert!(!cache.file.exists());
    }

    #[test]
    fn creates_the_key_before_sealing() {
        let sandbox = Sandbox::new();
        let store = store(Some([1; 32]));

        cache(&sandbox, &store, "home")
            .keep("pair", "", NOW)
            .unwrap();

        assert_eq!(store.ensured.get(), 1);
    }

    #[test]
    fn fails_when_the_key_cannot_be_created() {
        let sandbox = Sandbox::new();
        let store = FakeStore {
            creatable: false,
            ..store(Some([1; 32]))
        };
        let cache = cache(&sandbox, &store, "home");

        assert!(cache.keep("pair", "", NOW).is_err());
        assert!(!cache.file.exists());
    }

    #[test]
    fn fails_when_the_key_cannot_sign() {
        let sandbox = Sandbox::new();
        let store = store(None);
        assert!(
            cache(&sandbox, &store, "home")
                .keep("pair", "", NOW)
                .is_err()
        );
    }

    #[test]
    fn slides_the_window_on_a_read_past_its_halfway_mark() {
        let sandbox = Sandbox::new();
        let store = store(Some([1; 32]));
        let cache = cache(&sandbox, &store, "home");
        cache.keep("pair", "", NOW).unwrap();

        let _ = cache.read(NOW + IDLE / 2 + 1, "");

        assert_eq!(expiry_of(&cache.file), NOW + IDLE / 2 + 1 + IDLE);
    }

    #[test]
    fn leaves_the_window_alone_before_its_halfway_mark() {
        let sandbox = Sandbox::new();
        let store = store(Some([1; 32]));
        let cache = cache(&sandbox, &store, "home");
        cache.keep("pair", "", NOW).unwrap();

        let _ = cache.read(NOW + IDLE / 2 - 1, "");

        assert_eq!(expiry_of(&cache.file), NOW + IDLE);
    }

    #[cfg(unix)]
    #[test]
    fn writes_the_cache_private() {
        use std::os::unix::fs::PermissionsExt;
        let sandbox = Sandbox::new();
        let store = store(Some([1; 32]));
        let cache = cache(&sandbox, &store, "home");
        let directory = cache.file.parent().unwrap();
        std::fs::create_dir_all(directory).unwrap();
        std::fs::set_permissions(directory, std::fs::Permissions::from_mode(0o755)).unwrap();

        cache.keep("pair", "", NOW).unwrap();

        let mode =
            |path: &std::path::Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&cache.file), 0o600);
        assert_eq!(mode(cache.file.parent().unwrap()), 0o700);
    }

    #[test]
    fn starts_with_an_empty_epoch() {
        let sandbox = Sandbox::new();
        let store = store(Some([1; 32]));
        assert_eq!(cache(&sandbox, &store, "home").epoch(), "");
    }

    #[test]
    fn moves_to_a_new_epoch_on_each_bump() {
        let sandbox = Sandbox::new();
        let store = store(Some([1; 32]));
        let cache = cache(&sandbox, &store, "home");

        cache.bump_epoch(NOW).unwrap();
        let first = cache.epoch();
        cache.bump_epoch(NOW).unwrap();

        assert_ne!(first, "");
        assert_ne!(cache.epoch(), first);
    }

    #[test]
    fn discards_the_cache_file() {
        let sandbox = Sandbox::new();
        let store = store(Some([1; 32]));
        let cache = cache(&sandbox, &store, "home");
        cache.keep("pair", "", NOW).unwrap();

        cache.discard();

        assert!(!cache.file.exists());
    }

    #[test]
    fn lists_the_cache_files_in_order_with_their_instances() {
        let sandbox = Sandbox::new();
        let dir = sandbox.root().join("state");
        std::fs::create_dir_all(&dir).unwrap();
        for name in [
            "cache-parents.json",
            "epoch",
            "cache-cabin.json",
            "cache-x.json.1.tmp",
        ] {
            std::fs::write(dir.join(name), "").unwrap();
        }

        let found: Vec<Instance> = files(&dir)
            .into_iter()
            .map(|(instance, _)| instance)
            .collect();

        assert_eq!(
            found,
            [
                Instance::Named("cabin".into()),
                Instance::Named("parents".into())
            ]
        );
    }

    #[test]
    fn keeps_an_instances_cache_in_its_profiles_directory() {
        let store = store(Some([1; 32]));
        let profile = crate::profile::named("hass", None).unwrap();

        let cache = Cache::for_instance(
            &store,
            std::path::Path::new("/state"),
            &profile,
            &Instance::Named("home".into()),
            IDLE,
        );

        assert_eq!(
            (cache.file.as_path(), cache.epoch_file.as_path()),
            (
                std::path::Path::new("/state/hass/cache-home.json"),
                std::path::Path::new("/state/hass/epoch")
            )
        );
    }

    #[test]
    fn binds_the_profile_its_search_and_the_instance() {
        let store = store(Some([1; 32]));
        let profile = crate::profile::named("hass", Some("Other".into())).unwrap();

        let cache = Cache::for_instance(
            &store,
            std::path::Path::new("/state"),
            &profile,
            &Instance::Named("home".into()),
            IDLE,
        );

        assert_eq!(cache.bound, ["hass", "Other", "home"]);
    }

    #[test]
    fn has_no_expiry_without_a_cache() {
        let sandbox = Sandbox::new();
        assert_eq!(expiry_of(&sandbox.root().join("absent.json")), 0);
    }
}
