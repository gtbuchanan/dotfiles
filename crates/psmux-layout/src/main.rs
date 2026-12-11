//! `psmux-layout snapshot|autosave|restore`: saves every session, window
//! and pane on a psmux server to `~/.psmux/layout.json`, once or on an
//! interval, and rebuilds them after a reboot. The options are in `USAGE`.
//!
//! Every failure past the arguments exits 0 silently: all three run in the
//! background with no one to report to.

use dotfiles_psmux_layout::autosave::{INTERVAL, watch};
use dotfiles_psmux_layout::layout::Layout;
use dotfiles_psmux_layout::lock::{beside, hold, serialized};
use dotfiles_psmux_layout::restore::{Clock, IDLE_TIMEOUT, restore};
use dotfiles_psmux_layout::save::{Target, save, target};
use dotfiles_psmux_layout::server::Psmux;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

const USAGE: &str = "usage: psmux-layout snapshot [--root DIR] [--layout FILE] [--namespace NAME]
       psmux-layout autosave [--root DIR] [--layout FILE] [--namespace NAME] [--interval SECONDS]
       psmux-layout restore [--layout FILE] [--idle-timeout SECONDS]";

/// What the command line asks for.
enum Command {
    Snapshot(Snapshot),
    Autosave(Autosave),
    Restore(Restore),
}

/// Where a snapshot reads pane records from and writes the layout to.
struct Files {
    records: PathBuf,
    layout: PathBuf,
}

/// One snapshot of the server `namespace` names, or the pane's own.
struct Snapshot {
    files: Files,
    namespace: Option<String>,
}

/// A snapshot every `interval` of the server `namespace` names.
struct Autosave {
    files: Files,
    namespace: String,
    interval: Duration,
}

/// The layout saved at `layout` rebuilt, waiting `idle_timeout` on a pane.
struct Restore {
    layout: PathBuf,
    idle_timeout: Duration,
}

impl Command {
    /// The command `args` ask for, if they make a valid invocation.
    fn parse(args: &[String], home: &Path) -> Option<Self> {
        let (command, rest) = args.split_first()?;
        let flags = flags(rest)?;
        match command.as_str() {
            "snapshot" => Snapshot::parse(&flags, home).map(Self::Snapshot),
            "autosave" => Autosave::parse(&flags, home).map(Self::Autosave),
            "restore" => Restore::parse(&flags, home).map(Self::Restore),
            _ => None,
        }
    }
}

impl Files {
    fn new(home: &Path) -> Self {
        Self {
            records: home.join(".claude/panes"),
            layout: home.join(".psmux/layout.json"),
        }
    }

    /// Takes `flag`'s `value` if it names one of the files.
    fn set(&mut self, flag: &str, value: &str) -> bool {
        match flag {
            "--root" => self.records = PathBuf::from(value),
            "--layout" => self.layout = PathBuf::from(value),
            _ => return false,
        }
        true
    }

    /// Takes one snapshot of `target`'s server, or leaves it to a snapshot
    /// already running.
    fn take(&self, server: &Psmux, target: &Target) {
        if let Some(dir) = self.layout.parent()
            && std::fs::create_dir_all(dir).is_err()
        {
            return;
        }
        serialized(&self.layout, || {
            save(
                server,
                target,
                &self.records,
                &self.layout,
                SystemTime::now(),
            );
        });
    }
}

impl Snapshot {
    fn parse(flags: &[(&str, &str)], home: &Path) -> Option<Self> {
        let mut snapshot = Self {
            files: Files::new(home),
            namespace: None,
        };
        for &(flag, value) in flags {
            match flag {
                "--namespace" => snapshot.namespace = Some(value.to_owned()),
                _ if snapshot.files.set(flag, value) => {}
                _ => return None,
            }
        }
        Some(snapshot)
    }

    fn run(&self) {
        let tmux = std::env::var("TMUX").ok();
        let Some(target) = target(self.namespace.as_deref(), tmux.as_deref()) else {
            return;
        };
        if let Some(server) = Psmux::find(&target.namespace) {
            self.files.take(&server, &target);
        }
    }
}

impl Autosave {
    fn parse(flags: &[(&str, &str)], home: &Path) -> Option<Self> {
        let mut autosave = Self {
            files: Files::new(home),
            namespace: "default".to_owned(),
            interval: INTERVAL,
        };
        for &(flag, value) in flags {
            match flag {
                "--namespace" => value.clone_into(&mut autosave.namespace),
                "--interval" => autosave.interval = seconds(value)?,
                _ if autosave.files.set(flag, value) => {}
                _ => return None,
            }
        }
        Some(autosave)
    }

    /// Loops until the server goes, unless another loop already holds the
    /// lock. A loop has no pane, so its server never comes from `$TMUX`,
    /// which names whatever started it, if anything.
    fn run(&self) {
        let target = Target {
            namespace: self.namespace.clone(),
            server_pid: None,
        };
        let Some(server) = Psmux::find(&target.namespace) else {
            return;
        };
        if let Some(dir) = self.files.layout.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let Some(_running) = hold(&beside(&self.files.layout, ".autosave")) else {
            return;
        };
        watch(&server, self.interval, std::thread::sleep, || {
            self.files.take(&server, &target);
        });
    }
}

impl Restore {
    fn parse(flags: &[(&str, &str)], home: &Path) -> Option<Self> {
        let mut restore = Self {
            layout: home.join(".psmux/layout.json"),
            idle_timeout: IDLE_TIMEOUT,
        };
        for &(flag, value) in flags {
            match flag {
                "--layout" => restore.layout = PathBuf::from(value),
                "--idle-timeout" => restore.idle_timeout = seconds(value)?,
                _ => return None,
            }
        }
        Some(restore)
    }

    /// Reads the layout once, before anything else: agent sessions started
    /// on this server snapshot it into the same file while the restore runs,
    /// and reading it again would rebuild from what this server already holds.
    fn run(&self) {
        let Some(layout) = std::fs::read_to_string(&self.layout)
            .ok()
            .and_then(|text| serde_json::from_str::<Layout>(&text).ok())
        else {
            return;
        };
        if let Some(server) = Psmux::find(&layout.namespace) {
            restore(&server, &Wall(Instant::now()), &layout, self.idle_timeout);
        }
    }
}

/// The clock a restore waits on.
struct Wall(Instant);

impl Clock for Wall {
    fn now(&self) -> Duration {
        self.0.elapsed()
    }

    fn sleep(&self, duration: Duration) {
        std::thread::sleep(duration);
    }
}

/// `args` as `--flag value` pairs, if every flag has its value.
fn flags(args: &[String]) -> Option<Vec<(&str, &str)>> {
    args.chunks(2)
        .map(|pair| match pair {
            [flag, value] if flag.starts_with("--") => Some((flag.as_str(), value.as_str())),
            _ => None,
        })
        .collect()
}

fn seconds(value: &str) -> Option<Duration> {
    Duration::try_from_secs_f64(value.parse().ok()?).ok()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let home = std::env::home_dir().unwrap_or_default();
    match Command::parse(&args, &home) {
        Some(Command::Snapshot(snapshot)) => snapshot.run(),
        Some(Command::Autosave(autosave)) => autosave.run(),
        Some(Command::Restore(restore)) => restore.run(),
        None => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    }
}
