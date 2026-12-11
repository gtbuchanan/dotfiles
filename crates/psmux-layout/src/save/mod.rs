//! Taking a snapshot: reading the server, writing the layout, and keeping
//! its history.
//!
//! Every failure is silent: a snapshot runs in the background off an agent's
//! hook or the autosave loop, with no one to report to, and writing nothing
//! costs a restore some freshness rather than correctness.

use crate::layout::Layout;
use crate::server::Server;
use crate::snapshot;
use dotfiles_pane_session::key;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The server a snapshot reads, and the pid that tells its lifetime apart.
#[derive(Debug, PartialEq, Eq)]
pub struct Target {
    pub namespace: String,
    pub server_pid: Option<String>,
}

/// The server to read, from `--namespace` or else `$TMUX`.
///
/// Nothing psmux launches has a usable `$TMUX`: a `run-shell` at server boot
/// inherits whatever started the server, which names an unrelated server or
/// none at all. `--namespace` names the server for a caller with no pane of
/// its own, and only `$TMUX` carries the pid, so a layout taken that way
/// records none. With neither, the server can't be identified, and the
/// snapshot writes nothing rather than guess.
#[must_use]
pub fn target(namespace: Option<&str>, tmux: Option<&str>) -> Option<Target> {
    match (namespace, tmux.filter(|tmux| !tmux.is_empty())) {
        (Some(namespace), _) => Some(Target {
            namespace: namespace.to_owned(),
            server_pid: None,
        }),
        (None, Some(tmux)) => Some(Target {
            namespace: dotfiles_pane_session::namespace(Some(tmux)),
            server_pid: snapshot::server_pid(tmux),
        }),
        (None, None) => None,
    }
}

/// Reads `server` for `target` and writes its layout to `layout`, each pane
/// carrying the session its record under `records` names.
pub fn save(server: &impl Server, target: &Target, records: &Path, layout: &Path, now: SystemTime) {
    let Some(rows) = server.run(&["list-panes", "-a", "-F", snapshot::ROW_FORMAT]) else {
        return;
    };
    let sessions = snapshot::sessions(&rows, |pane| {
        recorded_session(&records.join(format!("{}.json", key(&target.namespace, pane))))
    });
    if sessions.is_empty() {
        return;
    }
    let saved = Layout {
        namespace: target.namespace.clone(),
        saved: Some(humantime::format_rfc3339_seconds(now).to_string()),
        server_pid: target.server_pid.clone(),
        sessions,
    };
    let history = history_dir(layout);
    if write(layout, &saved).is_ok() {
        keep_in_history(&history, &saved, now);
    }
    sweep(&history, now);
}

/// The session the pane record at `path` names, if it can be read and names
/// one. A corrupt record costs its pane the session, not the snapshot.
fn recorded_session(path: &Path) -> Option<String> {
    let record: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
    record["sessionId"]
        .as_str()
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
}

/// Beside the layout rather than at a path of its own, so `--layout` moves
/// the history with the file it is a history of.
fn history_dir(layout: &Path) -> PathBuf {
    layout
        .parent()
        .unwrap_or_else(|| Path::new(""))
        .join("layouts")
}

/// Replaces `layout` with `saved` whole, so a restore reading mid-write
/// never sees half a file.
fn write(layout: &Path, saved: &Layout) -> std::io::Result<()> {
    if let Some(dir) = layout.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let text = serde_json::to_string_pretty(saved).map_err(std::io::Error::other)?;
    dotfiles_fs::replace(layout, format!("{text}\n").as_bytes())
}

/// The history's entries, oldest first.
fn history_entries(history: &Path) -> Vec<PathBuf> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(history).map_or_else(
        |_| Vec::new(),
        |dir| {
            dir.flatten()
                .filter(|entry| snapshot::is_history_entry(&entry.file_name().to_string_lossy()))
                .map(|entry| entry.path())
                .collect()
        },
    );
    entries.sort();
    entries
}

/// Keeps a copy of `saved`, so a restore that rebuilt nothing can be
/// reconstructed from the layout taken before the reboot. Nothing else holds
/// it: the boot's own snapshot replaces the live layout within minutes, and
/// a new server hands out pane ids from %1, so the sessions started after the
/// reboot overwrite the records naming the panes open before it.
///
/// A layout that restores as the newest entry adds none: with a snapshot
/// every fifteen minutes, an idle machine would otherwise write ninety-odd
/// identical copies a day, as tmux-resurrect drops a save matching its
/// `last`. An entry that can't be read keeps the save, the cheaper way to be
/// wrong.
fn keep_in_history(history: &Path, saved: &Layout, now: SystemTime) {
    let repeats = history_entries(history)
        .last()
        .and_then(|newest| std::fs::read_to_string(newest).ok())
        .and_then(|text| serde_json::from_str::<Layout>(&text).ok())
        .is_some_and(|newest| newest.restores_as(saved));
    if repeats {
        return;
    }
    let Ok(text) = serde_json::to_string_pretty(saved) else {
        return;
    };
    let _ = std::fs::create_dir_all(history).and_then(|()| {
        std::fs::write(
            history.join(snapshot::history_name(now, std::process::id())),
            text + "\n",
        )
    });
}

/// Deletes the history past the retention window, as [`snapshot::swept`]
/// chooses.
fn sweep(history: &Path, now: SystemTime) {
    let Some(cutoff) = now.checked_sub(snapshot::RETENTION) else {
        return;
    };
    let entries: Vec<_> = history_entries(history)
        .into_iter()
        .map(|path| {
            let modified = std::fs::metadata(&path)
                .and_then(|metadata| metadata.modified())
                .ok();
            (path, modified)
        })
        .collect();
    for path in snapshot::swept(&entries, cutoff) {
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests;
