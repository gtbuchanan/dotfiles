//! `pane-session <agent> --record|--forget|--resolve [--root DIR]`: pairs a
//! tmux or psmux pane with the agent session started in it, so a pane can
//! resume its own conversation rather than the newest one in its directory.
//!
//! `claude --continue` resolves the most recent transcript for the working
//! directory, and records nothing about which pane produced it, so two panes
//! in one repo resume the same conversation. `SessionStart` runs --record to
//! write the pane's session id, `ccr` runs --resolve to read it back, and
//! `SessionEnd` runs --forget to delete it once that session ends, so a closed
//! pane leaves nothing for an unrelated later one to inherit. tmux and psmux
//! both export `TMUX_PANE` into the pane, so the pane id arrives the same way
//! on every platform.
//!
//! Every failure in a hook is silent and exits 0: a `SessionStart` hook that
//! fails surfaces as an error on a session that is otherwise fine, and the
//! cost of recording nothing is that `ccr` falls back to `--continue`.
//!
//! A successful --record or --forget also starts `~/.psmux/psmux-snapshot`
//! in the background, so psmux-restore has a fresh copy of the whole layout
//! to work from after a reboot.

use dotfiles_pane_session::{Agent, RETENTION_SECONDS, key, namespace, owned_by, resolve};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const USAGE: &str =
    "usage: pane-session <agent> --record|--forget|--resolve [--root DIR]\nagents: claude";

#[derive(Clone, Copy)]
enum Mode {
    Record,
    Forget,
    Resolve,
}

fn usage() -> ! {
    eprintln!("{USAGE}");
    std::process::exit(2);
}

/// The agent, mode and records directory the arguments name, if they make a
/// valid invocation.
fn parse(args: &[String], home: &Path) -> Option<(Agent, Mode, PathBuf)> {
    let (agent, rest) = args.split_first()?;
    let agent = Agent::parse(agent)?;
    let mut mode = None;
    let mut root = None;
    let mut rest = rest.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--record" => mode = Some(Mode::Record),
            "--forget" => mode = Some(Mode::Forget),
            "--resolve" => mode = Some(Mode::Resolve),
            "--root" => root = Some(PathBuf::from(rest.next()?)),
            _ => return None,
        }
    }
    Some((agent, mode?, root.unwrap_or_else(|| agent.records(home))))
}

/// `path` as a record spells a directory. On Windows that is forward
/// slashes, as the shell script that wrote the first records spelled them,
/// so those records still match.
fn spelling(path: &Path) -> String {
    let text = path.to_string_lossy();
    if cfg!(windows) {
        text.replace('\\', "/")
    } else {
        text.into_owned()
    }
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

fn stdin() -> String {
    let mut payload = String::new();
    let _ = std::io::stdin().read_to_string(&mut payload);
    payload
}

/// Deletes every record older than the retention window. --forget only
/// reaches a record when the agent runs `SessionEnd` for the session that owns
/// it, which a crash or a power loss skips, so this bounds an unreaped
/// record's age.
fn prune(root: &Path, now: u64) {
    let threshold = now.saturating_sub(RETENTION_SECONDS);
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .filter(|path| {
            std::fs::read_to_string(path)
                .is_ok_and(|text| dotfiles_pane_session::is_stale(&text, threshold))
        })
        .for_each(|path| {
            let _ = std::fs::remove_file(path);
        });
}

/// Writes `contents` beside `path` and moves it into place, so a concurrent
/// --resolve reads either the previous record or this one, never half of one.
fn replace(path: &Path, contents: &str) -> std::io::Result<()> {
    let mut staging = path.as_os_str().to_owned();
    staging.push(format!(".{}", std::process::id()));
    let staging = PathBuf::from(staging);
    let written = std::fs::write(&staging, contents).and_then(|()| std::fs::rename(&staging, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&staging);
    }
    written
}

/// The first `name` on PATH, spelled with the platform's executable suffix.
///
/// `Command` on Windows searches System32 before PATH, and System32 holds
/// WSL's bash.exe, which can't open a Windows path. Searching PATH alone
/// finds Git Bash's instead.
fn on_path(name: &str) -> Option<PathBuf> {
    let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|dir| dir.join(&file))
        .find(|candidate| candidate.is_file())
}

/// Starts psmux-snapshot in the background, so a slow or missing one never
/// delays the hook. It is a bash script, run through the bash on PATH so
/// that Git Bash supplies the interpreter on Windows.
fn snapshot(home: &Path, root: &Path) {
    let script = home.join(".psmux/psmux-snapshot");
    if script.is_file()
        && let Some(bash) = on_path("bash")
    {
        let _ = Command::new(bash)
            .arg(script)
            .arg("--root")
            .arg(root)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let home = std::env::home_dir().unwrap_or_default();
    let Some((agent, mode, root)) = parse(&args, &home) else {
        usage();
    };

    let Some(pane) = std::env::var("TMUX_PANE")
        .ok()
        .filter(|pane| !pane.is_empty())
    else {
        return;
    };
    let namespace = namespace(std::env::var("TMUX").ok().as_deref());
    let path = root.join(format!("{}.json", key(&namespace, &pane)));
    let cwd = std::env::current_dir().map_or_else(|_| String::new(), |cwd| spelling(&cwd));

    match mode {
        Mode::Record => {
            let now = now();
            prune(&root, now);
            let Some(session) = agent.session_id(&stdin()) else {
                return;
            };
            let contents = dotfiles_pane_session::record(&cwd, &namespace, &pane, now, &session);
            if std::fs::create_dir_all(&root)
                .and_then(|()| replace(&path, &contents))
                .is_ok()
            {
                snapshot(&home, &root);
            }
        }
        Mode::Forget => {
            let Ok(text) = std::fs::read_to_string(&path) else {
                return;
            };
            let ended = agent.session_id(&stdin()).unwrap_or_default();
            if owned_by(&text, &ended) && std::fs::remove_file(&path).is_ok() {
                snapshot(&home, &root);
            }
        }
        Mode::Resolve => {
            if let Some(session) = std::fs::read_to_string(&path)
                .ok()
                .and_then(|text| resolve(&text, &cwd))
            {
                println!("{session}");
            }
        }
    }
}
