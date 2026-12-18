//! `ssh-askpass`: `SSH_ASKPASS` on Termux and Windows. OpenSSH passes the
//! prompt as the sole argument and reads the answer from stdout, so nothing
//! else is written there.
//!
//! `SSH_ASKPASS_REQUIRE=force` routes every prompt here, so a failure aborts
//! the connection: a host-key question always gets an answer, and a host
//! password the vault can't supply falls back to a dialog. Only a cancelled
//! dialog gives none.

/* The binary by its prefix path, not the ssh wrapper PATH finds first,
 * which can start and seed an agent, raising a fingerprint, just to parse
 * the config. */
#[cfg(unix)]
fn main() {
    let dialog = dotfiles_ssh_askpass::termux::TermuxDialog {
        program: "termux-dialog".into(),
    };
    run(
        &dialog,
        dotfiles_termux::bin(&dotfiles_termux::prefix(), "ssh"),
    );
}

/* ssh runs this directly, so the prompt arrives whole, newlines and all. */
#[cfg(windows)]
fn main() {
    run(&dotfiles_ssh_askpass::windows::WindowsDialog, "ssh".into());
}

#[cfg(not(any(unix, windows)))]
fn main() {
    eprintln!("ssh-askpass: this helper runs on Termux and Windows only");
    std::process::exit(1);
}

/// Answers the prompt in this process's arguments through `dialog`, with
/// host passwords from the vault, resolving hosts through `ssh`.
#[cfg(any(unix, windows))]
fn run(dialog: &dyn dotfiles_ssh_askpass::app::Dialog, ssh: std::path::PathBuf) {
    use dotfiles_ssh_askpass::app::answer;
    use dotfiles_ssh_askpass::vault::VaultPasswords;
    use std::io::Write;

    /* Lossy, not args(), which panics on a prompt that isn't UTF-8, as one
     * naming a key path can be: a panic would abort the connection. */
    let prompt = std::env::args_os().nth(1).map_or_else(
        || "Enter passphrase".into(),
        |prompt| prompt.to_string_lossy().into_owned(),
    );
    let vault = dotfiles_vault::system::vault().unwrap_or_else(|problem| {
        eprintln!("ssh-askpass: {problem}");
        std::process::exit(1);
    });
    let passwords = VaultPasswords { vault, ssh };
    match answer(&prompt, dialog, &passwords, &mut std::io::stderr()) {
        Some(answer) => {
            let mut stdout = std::io::stdout();
            let _ = stdout.write_all(answer.as_bytes());
            let _ = stdout.flush();
        }
        None => std::process::exit(1),
    }
}
