//! `hass-cli` on Termux and Windows: runs hass-cli with its server and token
//! in its environment and nowhere else.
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

/* Windows has no exec, so this waits on hass-cli and exits with its code,
 * holding the same token in its own environment for that long. hass-cli is
 * an .exe, so the arguments reach it as given: a .cmd in between would have
 * cmd parse them again, and a JSON argument's quotes and pipes with them.
 * It runs the installed binary mise names, never the shim, which would find
 * this wrapper again. */
#[cfg(windows)]
fn main() {
    use std::process::{Command, Stdio};

    let installed = Command::new("mise")
        .args(["which", "hass-cli"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| dotfiles_hass_cli::installed(&output.stdout))
        .unwrap_or_else(|| {
            eprintln!(
                "hass-cli: mise has no hass-cli installed; run 'mise install' to install the pinned CLI"
            );
            std::process::exit(127);
        });
    let credential = dotfiles_vault::system::credential("hass").unwrap_or_else(|problem| {
        eprintln!("hass-cli: {problem}; run 'vault hass check'");
        std::process::exit(1);
    });

    /* Ctrl+C reaches every process on the console. Left to the default
     * handler, this would die at once and hand the prompt back while
     * hass-cli is still writing. Claiming the event keeps it waiting for
     * hass-cli, which handles the interrupt itself. Failing to install the
     * handler only brings back the default, so the error is dropped. */
    let _ = ctrlc::set_handler(|| {});

    let status = Command::new(&installed)
        .args(std::env::args_os().skip(1))
        .envs(dotfiles_hass_cli::environment(
            &credential.address,
            &credential.token,
        ))
        .status();
    match status {
        Ok(status) => std::process::exit(status.code().unwrap_or(1)),
        Err(error) => {
            eprintln!("hass-cli: can't run {}: {error}", installed.display());
            std::process::exit(126);
        }
    }
}

#[cfg(not(any(unix, windows)))]
fn main() {
    eprintln!("hass-cli: this wrapper runs on Termux and Windows only");
    std::process::exit(1);
}
