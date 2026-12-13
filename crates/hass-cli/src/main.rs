//! Termux's `hass-cli`: runs hass-cli with its server and token in its
//! environment and nowhere else.
//!
//! PATH puts ~/.local/bin/wrappers ahead of mise's shims, so agents, scripts
//! and shells all reach this rather than the binary. It runs only when someone
//! asked for hass-cli, so it may prompt to unlock the vault, and a failure is
//! hass-cli's alone. The instance comes from `HASS_VAULT_INSTANCE`.

#[cfg(unix)]
fn main() {
    use std::process::Command;

    let Some(home) = std::env::home_dir() else {
        eprintln!("hass-cli: can't find the home directory hass-cli is installed under");
        std::process::exit(127);
    };
    let Some(shim) = dotfiles_termux::mise_shim(&home, "hass-cli") else {
        eprintln!("hass-cli: mise shim not found; run 'mise install' to install the pinned CLI");
        std::process::exit(127);
    };
    let credential = dotfiles_vault::system::credential("hass").unwrap_or_else(|problem| {
        eprintln!("hass-cli: {problem}; run 'vault hass check'");
        std::process::exit(1);
    });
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
