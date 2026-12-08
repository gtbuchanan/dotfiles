//! `vault <profile> check|status|refresh|reset [--instance <id>]`: diagnoses
//! the credential a profile resolves from the vault, without printing it.

use dotfiles_vault::app::{World, run};
use dotfiles_vault::bw::Vault;
use dotfiles_vault::profile::Profile;
use dotfiles_vault::store::Store;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/* A week, sliding. A lapse costs a vault lookup, not a failure. */
const IDLE: u64 = 7 * 24 * 60 * 60;

fn var(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

/* One hardware key per profile, so resetting one leaves the others' caches
 * intact. Changing the alias or the context orphans the key and makes every
 * cache sealed under it unreadable. */
fn store(profile: &Profile) -> Box<dyn Store> {
    #[cfg(target_os = "android")]
    {
        let alias = format!("vault-{}-kek", profile.name);
        Box::new(dotfiles_vault::store::TermuxKeystore::new(
            &alias,
            &format!("{alias}/v1"),
        ))
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = profile;
        Box::new(dotfiles_vault::store::Unsupported)
    }
}

fn main() {
    let home = std::env::home_dir().unwrap_or_default();
    let state = var("XDG_STATE_HOME")
        .map_or_else(|| home.join(".local/state"), PathBuf::from)
        .join("vault");
    let vault = Vault {
        session_program: home.join(".local/bin/wrappers/bw"),
        bw: PathBuf::from("bw"),
    };
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    let world = World {
        var: &var,
        store: &store,
        vault: &vault,
        state,
        idle: IDLE,
        now,
    };
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = run(
        &args,
        &world,
        &mut std::io::stdout(),
        &mut std::io::stderr(),
    );
    std::process::exit(code);
}
