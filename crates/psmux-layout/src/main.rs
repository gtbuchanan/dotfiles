//! `psmux-layout snapshot|autosave|restore`: saves every session, window
//! and pane on a psmux server to `~/.psmux/layout.json`, once or on an
//! interval, and rebuilds them after a reboot. `--help` lists the options.
//!
//! Every failure past the arguments exits 0 silently: all three run in the
//! background with no one to report to.

use clap::{Args, Parser, Subcommand};
use dotfiles_psmux_layout::autosave::{INTERVAL, watch};
use dotfiles_psmux_layout::layout::Layout;
use dotfiles_psmux_layout::lock::{beside, hold, serialized};
use dotfiles_psmux_layout::restore::{Clock, IDLE_TIMEOUT, restore};
use dotfiles_psmux_layout::save::{Target, save, target};
use dotfiles_psmux_layout::server::Psmux;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// What the command line asks for.
#[derive(Parser)]
#[command(name = "psmux-layout")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Saves every session, window and pane on the server once.
    Snapshot(SnapshotArgs),
    /// Saves them every interval until the server goes.
    Autosave(AutosaveArgs),
    /// Rebuilds the saved layout.
    Restore(RestoreArgs),
}

#[derive(Args)]
struct FileArgs {
    /// The pane records [default: ~/.claude/panes]
    #[arg(long, value_name = "DIR")]
    root: Option<PathBuf>,
    /// The saved layout [default: ~/.psmux/layout.json]
    #[arg(long, value_name = "FILE")]
    layout: Option<PathBuf>,
}

#[derive(Args)]
struct SnapshotArgs {
    #[command(flatten)]
    files: FileArgs,
    /// The server to save [default: the pane's own, from $TMUX]
    #[arg(long, value_name = "NAME")]
    namespace: Option<String>,
}

#[derive(Args)]
struct AutosaveArgs {
    #[command(flatten)]
    files: FileArgs,
    /// The server to save
    #[arg(long, value_name = "NAME", default_value = "default")]
    namespace: String,
    /// Seconds between snapshots
    #[arg(long, value_name = "SECONDS", default_value_t = Seconds(INTERVAL))]
    interval: Seconds,
}

#[derive(Args)]
struct RestoreArgs {
    /// The saved layout [default: ~/.psmux/layout.json]
    #[arg(long, value_name = "FILE")]
    layout: Option<PathBuf>,
    /// Seconds a pane gets to settle before it is given up on
    #[arg(long, value_name = "SECONDS", default_value_t = Seconds(IDLE_TIMEOUT))]
    idle_timeout: Seconds,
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

impl Files {
    fn new(args: FileArgs, home: &Path) -> Self {
        Self {
            records: args.root.unwrap_or_else(|| home.join(".claude/panes")),
            layout: args.layout.unwrap_or_else(|| default_layout(home)),
        }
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
    fn new(args: SnapshotArgs, home: &Path) -> Self {
        Self {
            files: Files::new(args.files, home),
            namespace: args.namespace,
        }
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
    fn new(args: AutosaveArgs, home: &Path) -> Self {
        Self {
            files: Files::new(args.files, home),
            namespace: args.namespace,
            interval: args.interval.0,
        }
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
    fn new(args: RestoreArgs, home: &Path) -> Self {
        Self {
            layout: args.layout.unwrap_or_else(|| default_layout(home)),
            idle_timeout: args.idle_timeout.0,
        }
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

fn default_layout(home: &Path) -> PathBuf {
    home.join(".psmux/layout.json")
}

/// A duration given on the command line in seconds, fractions allowed.
#[derive(Clone)]
struct Seconds(Duration);

impl std::str::FromStr for Seconds {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        value
            .parse()
            .ok()
            .and_then(|seconds| Duration::try_from_secs_f64(seconds).ok())
            .map(Self)
            .ok_or_else(|| format!("'{value}' is not a number of seconds"))
    }
}

impl std::fmt::Display for Seconds {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{}", self.0.as_secs_f64())
    }
}

fn main() {
    let cli = Cli::parse();
    let Some(home) = std::env::home_dir() else {
        return;
    };
    match cli.command {
        Command::Snapshot(args) => Snapshot::new(args, &home).run(),
        Command::Autosave(args) => Autosave::new(args, &home).run(),
        Command::Restore(args) => Restore::new(args, &home).run(),
    }
}
