//! The real world `vault` and the wrappers run in: this host's credential
//! store, state directory, bw and clock. The rest of the crate takes these as
//! parameters, so nothing else reads the environment or the time.

use crate::bw::Vault;
use crate::cache::Cache;
use crate::instance::Instance;
use crate::profile::{self, Profile};
use crate::resolve;
use crate::select::Credential;
use crate::store::Store;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/* A lapse costs a vault lookup, not a failure. Windows keeps the four hours
 * its PowerShell resolver had: DPAPI unseals for any process running as the
 * user, with no presence check like the keystore's, so the window is what
 * bounds exposure there. */
/// The sliding idle window: a week, or four hours on Windows.
#[cfg(not(windows))]
pub const IDLE: u64 = 7 * 24 * 60 * 60;
/// The sliding idle window: a week, or four hours on Windows.
#[cfg(windows)]
pub const IDLE: u64 = 4 * 60 * 60;

/// The environment variable `name`, when it's set and not empty.
#[must_use]
pub fn var(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

/* One key per profile, so resetting one leaves the others' caches intact.
 * Changing the alias or the context orphans the key and makes every cache
 * sealed under it unreadable. */
/// The store holding `profile`'s key on this OS.
#[must_use]
pub fn store(profile: &Profile) -> Box<dyn Store> {
    let alias = format!("vault-{}-kek", profile.name);
    #[cfg(target_os = "android")]
    {
        Box::new(crate::store::TermuxKeystore::new(
            &alias,
            &format!("{alias}/v1"),
        ))
    }
    /* Beside the profile's caches, under a name no instance's cache file can
     * take. */
    #[cfg(windows)]
    {
        match state() {
            Ok(dir) => Box::new(crate::store::Dpapi {
                file: dir.join(profile.name).join("kek.dpapi"),
                context: format!("{alias}/v1"),
            }),
            Err(_) => Box::new(crate::store::Unsupported),
        }
    }
    #[cfg(not(any(target_os = "android", windows)))]
    {
        let _ = alias;
        Box::new(crate::store::Unsupported)
    }
}

/// Where each profile keeps its caches.
///
/// # Errors
///
/// When neither `XDG_STATE_HOME` nor the home directory is known.
pub fn state() -> Result<PathBuf, String> {
    let base = match var("XDG_STATE_HOME") {
        Some(dir) => PathBuf::from(dir),
        None => home()?.join(".local/state"),
    };
    Ok(base.join("vault"))
}

/// bw, and what holds its session.
///
/// # Errors
///
/// When the home directory the session's holder is installed under isn't
/// known.
#[cfg(not(windows))]
pub fn vault() -> Result<Vault, String> {
    Ok(Vault::through_wrapper(
        home()?.join(".local/bin/wrappers/bw"),
        PathBuf::from("bw"),
    ))
}

/* Windows has no bw wrapper yet, so the session comes from the PowerShell
 * script that caches it, and bw is pnpm's shim, which Command finds only by
 * its full name. */
/// bw, and what holds its session.
///
/// # Errors
///
/// When the home directory the session's holder is installed under isn't
/// known.
#[cfg(windows)]
pub fn vault() -> Result<Vault, String> {
    let script = home()?.join(".local/bin/bw-session-windows.ps1");
    Ok(Vault {
        session_program: PathBuf::from("pwsh"),
        session_args: vec![
            "-NoProfile".into(),
            "-NonInteractive".into(),
            "-File".into(),
            script.into(),
            "get".into(),
        ],
        bw: PathBuf::from("bw.cmd"),
    })
}

/// Seconds since the Unix epoch.
#[must_use]
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

/// The credential the profile called `name` resolves on this host, for a
/// wrapper to hand the tool it runs. Its instance comes from the profile's
/// environment variable, as `vault` takes it without `--instance`.
///
/// # Errors
///
/// Why it didn't resolve, naming what to fix.
pub fn credential(name: &str) -> Result<Credential, String> {
    let query = profile::query_env(name).and_then(var);
    let profile = profile::named(name, query).ok_or_else(|| format!("unknown profile: {name}"))?;
    let instance = Instance::chosen(&profile, None, &var)?;
    let store = store(&profile);
    let cache = Cache::for_instance(store.as_ref(), &state()?, &profile, &instance, IDLE);
    resolve::credential(
        &profile,
        &instance,
        &cache,
        &vault()?,
        now(),
        &mut std::io::stderr(),
    )
}

/* Without one, a path built on it would land relative to the working
 * directory. */
fn home() -> Result<PathBuf, String> {
    std::env::home_dir().ok_or_else(|| "can't find the home directory".to_owned())
}
