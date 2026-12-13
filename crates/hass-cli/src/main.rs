//! Termux's `hass-cli`: runs hass-cli with its server and token in its
//! environment and nowhere else.
//!
//! PATH puts ~/.local/bin/wrappers ahead of mise's shims, so agents, scripts
//! and shells all reach this rather than the binary. It runs only when someone
//! asked for hass-cli, so it may prompt to unlock the vault, and a failure is
//! hass-cli's alone. The instance comes from `HASS_VAULT_INSTANCE`.

#[cfg(unix)]
fn main() {
    use dotfiles_termux::{fail, installed_home, installed_shim};
    use std::process::Command;

    let shim = installed_shim(&installed_home("hass-cli", "hass-cli"), "hass-cli");
    let credential = dotfiles_vault::system::credential("hass")
        .unwrap_or_else(|problem| fail("hass-cli", &format!("{problem}; run 'vault hass check'")));
    let mut hass_cli = Command::new(shim);
    hass_cli
        .args(std::env::args_os().skip(1))
        .envs(dotfiles_hass_cli::environment(
            &credential.address,
            &credential.token,
        ));
    /* exec, so nothing outlives hass-cli holding the token. */
    dotfiles_termux::exec(&mut hass_cli, "hass-cli");
}

#[cfg(not(unix))]
fn main() {
    eprintln!("hass-cli: this wrapper runs on Termux only");
    std::process::exit(1);
}
