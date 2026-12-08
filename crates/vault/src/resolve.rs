//! Resolving a profile's credential: from the cache when it opens, else from
//! the vault, keeping what the vault returned.

use crate::bw::Vault;
use crate::cache::{Cache, Kept};
use crate::instance::Instance;
use crate::profile::Profile;
use crate::select::{Credential, select};
use std::io::Write;

/// The credential `profile` and `instance` name, at `now`. Notes that don't
/// stop it go to `err`.
///
/// # Errors
///
/// Why it didn't resolve, naming what to fix.
pub fn credential(
    profile: &Profile,
    instance: &Instance,
    cache: &Cache,
    vault: &Vault,
    now: u64,
    err: &mut dyn Write,
) -> Result<Credential, String> {
    /* Read once, so the slide and a fresh resolve are both judged against
     * the generation this run started in. */
    let epoch = cache.epoch();
    if let Some(credential) = cache
        .read(now, &epoch)
        .and_then(|cached| serde_json::from_str(&cached).ok())
    {
        return Ok(credential);
    }
    let session = vault.session()?;
    let items = vault.search(&session, &profile.query)?;
    let credential =
        select(&items, profile, instance).map_err(|refusal| refusal.explain(profile, instance))?;
    let encoded = serde_json::to_string(&credential).map_err(|error| error.to_string())?;
    if cache.keep(&encoded, &epoch, now)? == Kept::Superseded {
        let _ = writeln!(
            err,
            "vault: a refresh landed mid-resolve; not caching this result"
        );
    }
    Ok(credential)
}
