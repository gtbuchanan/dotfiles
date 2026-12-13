//! `ssh-agent-seed`: loads every SSH private key in the Bitwarden vault into
//! the agent `SSH_AUTH_SOCK` names. Termux's `start_agent()` override in
//! `~/.ssh/start_agent.sh` runs it after starting a fresh agent, and falls
//! back to a bare ssh-add when it fails.
//!
//! The session comes from the bw wrapper's `bw session key` and reaches bw
//! alone, never this process's environment, so it stays out of the agent,
//! ssh-add, and the shell that sourced `start_agent.sh`. Each key is
//! streamed to `ssh-add -` and never written to disk.
//!
//! Exits 0 when at least one key loaded, and 1 otherwise, so the caller can
//! fall back.

use dotfiles_ssh_agent_seed::{SshAdd, private_keys, seed};
use dotfiles_vault::system;

fn load() -> Result<(), String> {
    let vault = system::vault()?;
    let session = vault.session()?;
    let items = vault.list(&session)?;
    let keys = private_keys(&items);
    if keys.is_empty() {
        return Err("no vault item holds an SSH private key".into());
    }
    let agent = SshAdd {
        program: "ssh-add".into(),
    };
    /* Each reason is reported even when another key loads, since the cause
     * of one failure (ssh-add missing, the agent unreachable) is what
     * the summary alone would hide. */
    let seeded = seed(&keys, &agent);
    for reason in &seeded.failures {
        eprintln!("ssh-agent-seed: {reason}");
    }
    if seeded.loaded == 0 {
        return Err("no key in the vault reached the agent".into());
    }
    Ok(())
}

fn main() {
    if let Err(reason) = load() {
        eprintln!("ssh-agent-seed: {reason}");
        std::process::exit(1);
    }
}
