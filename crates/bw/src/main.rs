//! `bw` on Termux and Windows: runs the Bitwarden CLI with the cached session
//! in its environment and nowhere else, so a caller can run `bw get ...`
//! without carrying `BW_SESSION` itself. chezmoi's bitwarden template
//! functions run `bw` by name, and reach this: PATH puts
//! ~/.local/bin/wrappers ahead of the CLI it wraps.
//!
//! Only subcommands that decrypt the vault fetch the session, which can cost
//! a prompt; status, lock, login and the like pass straight through. A
//! caller already holding a session, in `BW_SESSION` or as `--session`,
//! keeps it and pays no prompt.
//!
//! `bw session` manages the cache. It is this wrapper's own subcommand; the
//! CLI has none by that name. `key` prints a credential, so a bare `bw
//! session` has no default: it prints usage and fails rather than put the
//! key on a terminal by accident.
//!
//! ```text
//! bw session key      the session key, for a caller that runs bw several
//!                     times on one unlock
//! bw session check    whether the cached session still unlocks the vault
//! bw session status   the vault's state and the cache's remaining window
//! bw session lock     lock the vault and drop the cache
//! bw session reset    lock, then delete the store's key as well
//! ```

#[cfg(unix)]
fn main() {
    use dotfiles_bw::app::{Outcome, run};
    use dotfiles_bw::bw::Program;
    use dotfiles_bw::prompt::{Fingerprint, Termux};
    use dotfiles_bw::session::Session;
    use dotfiles_vault::cache::Cache;
    use dotfiles_vault::system::{self, var};
    use std::ffi::OsString;
    use std::path::PathBuf;
    use std::process::Command;

    let Some(home) = std::env::home_dir() else {
        eprintln!("bw: can't find the home directory the Bitwarden CLI is installed under");
        std::process::exit(127);
    };
    let bw = Program {
        path: var("PNPM_HOME")
            .map_or_else(|| home.join(".local/share/pnpm"), PathBuf::from)
            .join("bin/bw"),
    };
    let store = store();
    let state = system::state()
        .unwrap_or_else(|problem| {
            eprintln!("bw: {problem}");
            std::process::exit(1);
        })
        .join("bw-session");
    /* Set BW_SESSION_NO_BIOMETRIC on a device with no enrolled fingerprint;
     * without it the gate fails closed. */
    let prompts = Termux {
        fingerprint: if var("BW_SESSION_NO_BIOMETRIC").is_some() {
            Fingerprint::Skipped
        } else {
            Fingerprint::Required("termux-fingerprint".into())
        },
        dialog: "termux-dialog".into(),
    };
    let session = Session {
        cache: Cache {
            store: store.as_ref(),
            file: state.join("session.json"),
            epoch_file: state.join("epoch"),
            idle: var("BW_SESSION_IDLE_TIMEOUT")
                .and_then(|seconds| seconds.parse().ok())
                .unwrap_or(IDLE),
            bound: vec!["bw-session".into()],
        },
        prompts: &prompts,
        bw: &bw,
        now: system::now(),
    };
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let outcome = run(
        &args,
        var("BW_SESSION").is_some(),
        &session,
        &mut std::io::stdout(),
        &mut std::io::stderr(),
    );
    match outcome {
        Outcome::Exit(code) => std::process::exit(code),
        Outcome::Exec(key) => {
            let mut command = Command::new(&bw.path);
            command.args(&args);
            if let Some(key) = key {
                command.env("BW_SESSION", key);
            }
            /* exec, so nothing outlives bw holding the session. */
            dotfiles_termux::exec(&mut command, "bw");
        }
    }
}

/// The sliding idle window, 30 days. bw has no vault timeout of its own, so
/// this is the one that locks it. Override with `BW_SESSION_IDLE_TIMEOUT`.
#[cfg(unix)]
const IDLE: u64 = 30 * 24 * 60 * 60;

/* Stable identifiers: changing the alias or the context orphans the hardware
 * key and makes every cached session unreadable. They differ from the shell
 * cache's `bw-session-kek`, whose envelope this can't read.
 * BW_SESSION_KEY_VALIDITY, in seconds, makes the key usable only that long
 * after a device unlock; it applies when the key is created. */
#[cfg(unix)]
fn store() -> Box<dyn dotfiles_vault::store::Store> {
    #[cfg(target_os = "android")]
    {
        use dotfiles_vault::store::TermuxKeystore;
        Box::new(TermuxKeystore {
            validity: dotfiles_vault::system::var("BW_SESSION_KEY_VALIDITY")
                .and_then(|seconds| seconds.parse().ok()),
            ..TermuxKeystore::new("vault-bw-session-kek", "vault-bw-session-kek/v1")
        })
    }
    #[cfg(not(target_os = "android"))]
    {
        Box::new(dotfiles_vault::store::Unsupported)
    }
}

/* Windows runs the standalone build the DSC user document installs, by path:
 * pnpm's bw is a batch shim, and cmd parses its arguments again. The desktop
 * app raises Windows Hello when bw unlocks, so nothing here prompts. There's
 * no exec, so this waits on bw and exits with its code, holding the session
 * in its own environment for that long. */
#[cfg(windows)]
fn main() {
    use dotfiles_bw::app::{Outcome, run};
    use dotfiles_bw::bw::Program;
    use dotfiles_bw::prompt::Desktop;
    use dotfiles_bw::session::Session;
    use dotfiles_vault::cache::Cache;
    use dotfiles_vault::store::Dpapi;
    use dotfiles_vault::system::{self, var};
    use std::ffi::OsString;
    use std::path::PathBuf;
    use std::process::Command;

    let bw = Program {
        path: var("LOCALAPPDATA")
            .map(|dir| PathBuf::from(dir).join(r"Programs\Bitwarden CLI\bw.exe"))
            .filter(|path| path.is_file())
            .unwrap_or_else(|| {
                eprintln!(
                    "bw: the Bitwarden CLI isn't installed; chezmoi apply installs it on personal hosts"
                );
                std::process::exit(127);
            }),
    };
    let state = system::state()
        .unwrap_or_else(|problem| {
            eprintln!("bw: {problem}");
            std::process::exit(1);
        })
        .join("bw-session");
    /* Stable identifiers: changing the file or the context orphans the key
     * and makes every cached session unreadable. */
    let store = Dpapi {
        file: state.join("kek.dpapi"),
        context: "vault-bw-session-kek/v1".into(),
    };
    let session = Session {
        cache: Cache {
            store: &store,
            file: state.join("session.json"),
            epoch_file: state.join("epoch"),
            idle: var("BW_SESSION_IDLE_TIMEOUT")
                .and_then(|seconds| seconds.parse().ok())
                .unwrap_or(IDLE),
            bound: vec!["bw-session".into()],
        },
        prompts: &Desktop,
        bw: &bw,
        now: system::now(),
    };
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let outcome = run(
        &args,
        var("BW_SESSION").is_some(),
        &session,
        &mut std::io::stdout(),
        &mut std::io::stderr(),
    );
    let key = match outcome {
        Outcome::Exit(code) => std::process::exit(code),
        Outcome::Exec(key) => key,
    };

    /* Ctrl+C reaches every process on the console. Left to the default
     * handler, this would die at once and hand the prompt back while bw is
     * still writing. Claiming the event keeps it waiting for bw, which handles
     * the interrupt itself. Failing to install the handler only brings back
     * the default, so the error is dropped. */
    let _ = ctrlc::set_handler(|| {});

    let mut command = Command::new(&bw.path);
    command.args(&args);
    if let Some(key) = key {
        command.env("BW_SESSION", key);
    }
    match command.status() {
        Ok(status) => std::process::exit(status.code().unwrap_or(1)),
        Err(error) => {
            eprintln!("bw: can't run {}: {error}", bw.path.display());
            std::process::exit(126);
        }
    }
}

/// The sliding idle window, four hours, as the PowerShell session cache it
/// replaces had: DPAPI unseals for any process running as the user, with no
/// gate like Termux's fingerprint, so the window is what bounds exposure.
/// Override with `BW_SESSION_IDLE_TIMEOUT`.
#[cfg(windows)]
const IDLE: u64 = 4 * 60 * 60;

#[cfg(not(any(unix, windows)))]
fn main() {
    eprintln!("bw: this wrapper runs on Termux and Windows only");
    std::process::exit(1);
}
