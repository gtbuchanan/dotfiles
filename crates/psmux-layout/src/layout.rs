//! The saved layout, as `~/.psmux/layout.json` and its history hold it.

use serde::{Deserialize, Serialize};

/// A whole server's layout at the moment a snapshot read it.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Layout {
    #[serde(default = "default_namespace")]
    pub namespace: String,
    /// When the snapshot was written, in RFC 3339 UTC.
    #[serde(default)]
    pub saved: Option<String>,
    /// The pid of the server the snapshot read, which separates one server's
    /// lifetime from the next. Only `$TMUX` carries it, so a snapshot taken
    /// from outside a pane records none.
    #[serde(default)]
    pub server_pid: Option<String>,
    pub sessions: Vec<Session>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct Session {
    pub name: String,
    pub windows: Vec<Window>,
}

/// A window, and the panes in it, in the order the server numbered them.
/// The indices describe the server that was saved; a restore never reads
/// them, since a new server numbers what it creates afresh.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct Window {
    #[serde(default)]
    pub index: u32,
    pub name: String,
    pub active: bool,
    pub layout: String,
    pub panes: Vec<Pane>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pane {
    #[serde(default)]
    pub index: u32,
    pub cwd: String,
    /// The agent session the pane last recorded, which a restore resumes.
    #[serde(default)]
    pub session_id: Option<String>,
}

fn default_namespace() -> String {
    "default".to_owned()
}

impl Layout {
    /// Whether `other` would restore the same thing. When and by whom each
    /// was saved differs on every save, so comparing whole layouts would
    /// find every save new.
    #[must_use]
    pub fn restores_as(&self, other: &Self) -> bool {
        self.namespace == other.namespace && self.sessions == other.sessions
    }
}

#[cfg(test)]
mod tests {
    use super::{Layout, Session};

    fn layout(saved: &str, server_pid: Option<&str>, session: &str) -> Layout {
        Layout {
            namespace: "default".to_owned(),
            saved: Some(saved.to_owned()),
            server_pid: server_pid.map(str::to_owned),
            sessions: vec![Session {
                name: session.to_owned(),
                windows: Vec::new(),
            }],
        }
    }

    #[test]
    fn restores_as_a_layout_saved_at_another_time_by_another_caller() {
        assert!(
            layout("2026-01-01T00:00:00Z", Some("1"), "main").restores_as(&layout(
                "2026-01-02T00:00:00Z",
                None,
                "main"
            ))
        );
    }

    #[test]
    fn does_not_restore_as_a_layout_with_other_sessions() {
        assert!(
            !layout("2026-01-01T00:00:00Z", None, "main").restores_as(&layout(
                "2026-01-01T00:00:00Z",
                None,
                "side"
            ))
        );
    }

    #[test]
    fn reads_a_layout_saved_without_indices() {
        let layout: Layout = serde_json::from_str(
            r#"{"namespace":"default","sessions":[{"name":"main","windows":[
                {"name":"one","layout":"L","active":true,
                 "panes":[{"cwd":"/repo","sessionId":null}]}]}]}"#,
        )
        .unwrap();
        assert_eq!(layout.sessions[0].windows[0].panes[0].cwd, "/repo");
    }

    #[test]
    fn reads_a_layout_without_a_namespace_as_the_default_servers() {
        let layout: Layout = serde_json::from_str(r#"{"sessions":[]}"#).unwrap();
        assert_eq!(layout.namespace, "default");
    }
}
