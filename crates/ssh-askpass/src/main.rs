//! `ssh-askpass`: Termux's `SSH_ASKPASS`. OpenSSH passes the prompt as the
//! sole argument and reads the answer from stdout, so nothing else is written
//! there.
//!
//! `SSH_ASKPASS_REQUIRE=force` routes every prompt here, so a failure aborts
//! the connection: a host-key question always gets an answer, and a host
//! password the vault can't supply falls back to a dialog. Only a cancelled
//! dialog gives none.

#[cfg(unix)]
fn main() {
    use dotfiles_ssh_askpass::app::answer;
    use dotfiles_ssh_askpass::termux::TermuxDialog;
    use dotfiles_ssh_askpass::vault::VaultPasswords;
    use std::io::Write;

    /* Lossy, not args(), which panics on a prompt that isn't UTF-8, as one
     * naming a key path can be: a panic would abort the connection. */
    let prompt = std::env::args_os().nth(1).map_or_else(
        || "Enter passphrase".into(),
        |prompt| prompt.to_string_lossy().into_owned(),
    );
    let dialog = TermuxDialog {
        program: "termux-dialog".into(),
    };
    /* The binary by its prefix path, not the ssh wrapper PATH finds first,
     * which can start and seed an agent, raising a fingerprint, just to
     * parse the config. */
    let vault = dotfiles_vault::system::vault().unwrap_or_else(|problem| {
        eprintln!("ssh-askpass: {problem}");
        std::process::exit(1);
    });
    let passwords = VaultPasswords {
        vault,
        ssh: dotfiles_termux::bin(&dotfiles_termux::prefix(), "ssh"),
    };
    match answer(&prompt, &dialog, &passwords, &mut std::io::stderr()) {
        Some(answer) => {
            let mut stdout = std::io::stdout();
            let _ = stdout.write_all(answer.as_bytes());
            let _ = stdout.flush();
        }
        None => std::process::exit(1),
    }
}

#[cfg(not(unix))]
fn main() {
    eprintln!("ssh-askpass: this helper runs on Termux only");
    std::process::exit(1);
}
