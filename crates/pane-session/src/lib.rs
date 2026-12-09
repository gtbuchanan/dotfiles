//! The pure parts of pane-session: what names a pane's record, what a record
//! holds, and what an agent's hook payload says.

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

/// How long a record outlives a `SessionEnd` that never ran, as after a crash.
pub const RETENTION_SECONDS: u64 = 30 * 24 * 60 * 60;

/// An agent whose hooks pane-session runs from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Agent {
    Claude,
}

impl Agent {
    /// The agent named `name` on the command line.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        (name == "claude").then_some(Self::Claude)
    }

    /// Where the agent's pane records live under `home`.
    #[must_use]
    pub fn records(self, home: &Path) -> PathBuf {
        match self {
            Self::Claude => home.join(".claude/panes"),
        }
    }

    /// The session a hook `payload` names, if it names one.
    #[must_use]
    pub fn session_id(self, payload: &str) -> Option<String> {
        let payload: Value = serde_json::from_str(payload).ok()?;
        let id = match self {
            Self::Claude => &payload["session_id"],
        };
        match id {
            Value::String(id) if !id.is_empty() => Some(id.clone()),
            Value::Number(id) => Some(id.to_string()),
            _ => None,
        }
    }
}

/// The server a pane belongs to, from `$TMUX`, which is
/// `<socket>,<server pid>,<session id>`. The socket's leaf is what separates
/// one server from another -- `-L other` puts `other` there -- while the pid
/// in its parent directory changes on every start, so keying on the leaf
/// survives a restart.
#[must_use]
pub fn namespace(tmux: Option<&str>) -> String {
    tmux.filter(|tmux| !tmux.is_empty())
        .and_then(|tmux| tmux.split(',').next())
        .and_then(|socket| socket.rsplit(['/', '\\']).next())
        .unwrap_or("default")
        .to_owned()
}

/// The file name, without its extension, of the record for `pane` on the
/// server `namespace`. Pane ids carry a '%' and server names are free text,
/// so both are reduced to what a file name can hold.
#[must_use]
pub fn key(namespace: &str, pane: &str) -> String {
    format!("{namespace}-{pane}")
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "._-".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// The record for `session` in `pane`, written at `now` from `cwd`, as one
/// line. psmux-snapshot reads every record through a single `jq -R`, which
/// joins a file's unterminated last line onto the next file's first, so a
/// record without its newline loses both.
#[must_use]
pub fn record(cwd: &str, namespace: &str, pane: &str, now: u64, session: &str) -> String {
    let record = json!({
        "cwd": cwd,
        "namespace": namespace,
        "paneId": pane,
        "recorded": humantime::format_rfc3339_seconds(UNIX_EPOCH + Duration::from_secs(now))
            .to_string(),
        "recordedEpoch": now,
        "sessionId": session,
    });
    format!("{record}\n")
}

fn field<'a>(record: &'a Value, name: &str) -> Option<&'a str> {
    record[name].as_str().filter(|value| !value.is_empty())
}

/// Whether the record `text` was written before `threshold`, in epoch
/// seconds. A record that can't be read, or carries no time, counts as
/// older than anything, so it is swept rather than kept by a missing field.
#[must_use]
pub fn is_stale(text: &str, threshold: u64) -> bool {
    serde_json::from_str::<Value>(text)
        .ok()
        .and_then(|record| record["recordedEpoch"].as_u64())
        .unwrap_or(0)
        < threshold
}

/// The session the record `text` names, if it was written from `cwd`. A
/// server hands out pane ids from %0 on each start, so a record can outlive
/// its pane, and the directory is what tells a stale one apart.
#[must_use]
pub fn resolve(text: &str, cwd: &str) -> Option<String> {
    let record: Value = serde_json::from_str(text).ok()?;
    (field(&record, "cwd") == Some(cwd))
        .then(|| field(&record, "sessionId").map(str::to_owned))
        .flatten()
}

/// Whether the session `ended` still owns the record `text`. A pane can
/// start a second session before the first one's `SessionEnd` runs, and the
/// record then belongs to the newer one.
#[must_use]
pub fn owned_by(text: &str, ended: &str) -> bool {
    serde_json::from_str::<Value>(text)
        .is_ok_and(|record| field(&record, "sessionId") == Some(ended))
}

#[cfg(test)]
mod tests {
    use super::{Agent, is_stale, key, namespace, owned_by, record, resolve};

    #[test]
    fn names_the_default_server_outside_tmux() {
        assert_eq!(namespace(None), "default");
    }

    #[test]
    fn names_the_server_by_its_sockets_leaf() {
        assert_eq!(namespace(Some("/tmp/psmux-37668/other,60648,0")), "other");
    }

    #[test]
    fn names_a_windows_server_by_its_sockets_leaf() {
        assert_eq!(namespace(Some(r"C:\Users\me\.psmux\work,60648,0")), "work");
    }

    #[test]
    fn keys_a_record_by_server_and_pane() {
        assert_eq!(key("default", "%3"), "default-_3");
    }

    #[test]
    fn keeps_a_key_to_what_a_file_name_can_hold() {
        assert_eq!(key("a b/c", "%1"), "a_b_c-_1");
    }

    #[test]
    fn finds_a_record_older_than_the_threshold_stale() {
        assert!(is_stale(r#"{"recordedEpoch":10}"#, 11));
    }

    #[test]
    fn keeps_a_record_at_the_threshold() {
        assert!(!is_stale(r#"{"recordedEpoch":11}"#, 11));
    }

    #[test]
    fn finds_a_record_without_a_time_stale() {
        assert!(is_stale(r#"{"sessionId":"x"}"#, 1));
    }

    #[test]
    fn finds_an_unreadable_record_stale() {
        assert!(is_stale("{", 1));
    }

    #[test]
    fn reads_claudes_session_id() {
        assert_eq!(
            Agent::Claude.session_id(r#"{"session_id":"abc"}"#),
            Some("abc".to_owned())
        );
    }

    #[test]
    fn reads_no_session_from_an_empty_id() {
        assert_eq!(Agent::Claude.session_id(r#"{"session_id":""}"#), None);
    }

    #[test]
    fn a_record_carries_its_time_in_utc() {
        let text = record("/repo", "default", "%3", 1_796_840_265, "abc");
        let record: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(record["recorded"], "2026-12-09T18:17:45Z");
    }

    #[test]
    fn a_record_ends_its_line() {
        assert!(record("/repo", "default", "%3", 0, "abc").ends_with('\n'));
    }

    #[test]
    fn resolves_a_record_written_from_the_same_directory() {
        let text = record("/repo", "default", "%3", 0, "abc");
        assert_eq!(resolve(&text, "/repo"), Some("abc".to_owned()));
    }

    #[test]
    fn resolves_nothing_from_a_record_without_a_session() {
        assert_eq!(resolve(r#"{"cwd":"/repo"}"#, "/repo"), None);
    }

    #[test]
    fn finds_a_record_owned_by_the_session_it_names() {
        assert!(owned_by(r#"{"sessionId":"abc"}"#, "abc"));
    }

    #[test]
    fn finds_a_record_without_a_session_owned_by_no_one() {
        assert!(!owned_by("{}", ""));
    }
}
