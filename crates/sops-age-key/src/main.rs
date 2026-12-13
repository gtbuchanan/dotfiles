//! `sops-age-key`: prints the SOPS age identity from the Bitwarden vault, for
//! sops to read through `SOPS_AGE_KEY_CMD`. The key then exists in this
//! process and in sops's memory for one run, and never in keys.txt, where
//! anything running as this user could read it without asking.
//!
//! The session comes from the bw wrapper's `bw session key` and reaches bw in
//! this process alone, so each read costs a fingerprint, which is the point:
//! an agent decrypting through sops becomes visible. It is a tripwire rather
//! than a boundary, though. The hardware key has no per-use authentication,
//! so code running as this user can derive the KEK and skip the dialog; see
//! crates/bw/src/session.rs.
//!
//! sops keeps this command's stderr to itself and reports only its exit
//! status, so nothing written there reaches whoever ran sops. `sops-age-key
//! check` reports the same outcome without printing the key.

use dotfiles_sops_age_key::{Command, DEFAULT_QUERY, command, identities, summary};
use dotfiles_vault::system;

/* The item is searched by name rather than opened by id, so it stays
 * renameable and no vault identifier is committed here. */
fn resolve() -> Result<Vec<String>, String> {
    let query = system::var("SOPS_AGE_KEY_ITEM").unwrap_or_else(|| DEFAULT_QUERY.into());
    let vault = system::vault()?;
    let session = vault.session()?;
    identities(&vault.search(&session, &query)?, &query)
}

/* Diagnostics go to stderr and failure to the exit status: stdout carries
 * the identity, so anything else written there would be parsed as one. */
fn fail(reason: &str) -> ! {
    eprintln!("sops-age-key: {reason}");
    std::process::exit(1);
}

fn main() {
    let arg = std::env::args().nth(1);
    match command(arg.as_deref()).unwrap_or_else(|reason| fail(&reason)) {
        Command::Identity => {
            for key in resolve().unwrap_or_else(|reason| fail(&reason)) {
                println!("{key}");
            }
        }
        Command::Check => match resolve() {
            Ok(keys) => println!("{}", summary(keys.len())),
            Err(reason) => {
                println!("no age identity resolved");
                fail(&reason);
            }
        },
    }
}
