//! Fixtures for restoring a layout against a fake psmux.
//!
//! The fake answers each command with an index unlike any saved one:
//! new-session reports window 30 pane 34, new-window 31.35, every split pane
//! 32, and an existing session's pane 7.33. An assertion on one of them
//! passes only if the restore targeted what psmux reported.

mod adopting;
mod creating;
mod reading;
mod typing;

use super::restore;
use crate::fake::{FakeClock, FakeServer};
use crate::layout::{Layout, Pane, Session, Window};
use std::cell::Cell;
use std::time::Duration;

const ID: &str = "11111111-2222-3333-4444-555555555555";

/// How the fake psmux answers.
#[derive(Clone)]
struct Psmux {
    /// What each pane of an existing session named "main" runs; `None` when
    /// no session is on the server.
    existing: Option<Vec<&'static str>>,
    /// What the existing pane runs on the first look only, as a profile
    /// still running at boot.
    first_look: Option<&'static str>,
    /// The column every pane's cursor is at in `list-panes -a`.
    cursor: u32,
}

impl Psmux {
    /// A server with nothing on it.
    fn empty() -> Self {
        Self {
            existing: None,
            first_look: None,
            cursor: 45,
        }
    }

    /// A server holding a session "main" whose panes run `commands`.
    fn running(commands: Vec<&'static str>) -> Self {
        Self {
            existing: Some(commands),
            ..Self::empty()
        }
    }

    /// A server holding the placeholder psmux creates at boot.
    fn with_placeholder() -> Self {
        Self::running(vec!["pwsh"])
    }

    fn server(self) -> FakeServer<impl Fn(&[&str]) -> Option<String>> {
        let looked = Cell::new(false);
        FakeServer::new(move |args: &[&str]| self.answer(args, &looked))
    }

    fn answer(&self, args: &[&str], looked: &Cell<bool>) -> Option<String> {
        let format = option(args, "-F").unwrap_or("");
        match args.first().copied()? {
            "new-session" => Some(render(format, "30", "34", "", 0)),
            "new-window" => Some(render(format, "31", "35", "", 0)),
            "split-window" => Some(render(format, "", "32", "", 0)),
            "show-options" => Some("C:\\Program Files\\PowerShell\\7\\pwsh.exe\n".to_owned()),
            "list-panes" if args.contains(&"-a") => Some(self.every_pane(format)),
            "list-panes" => self.session_panes(args, format, looked),
            _ => Some(String::new()),
        }
    }

    /// Every pane the restore could have made, each idle at pwsh.
    fn every_pane(&self, format: &str) -> String {
        [
            ("7", "33"),
            ("30", "34"),
            ("30", "32"),
            ("31", "35"),
            ("31", "32"),
        ]
        .iter()
        .map(|(window, pane)| render(format, window, pane, "pwsh", self.cursor))
        .collect()
    }

    /// The panes of the session `-t` names, if it is the existing one.
    fn session_panes(&self, args: &[&str], format: &str, looked: &Cell<bool>) -> Option<String> {
        let existing = self.existing.as_ref()?;
        (option(args, "-t") == Some("main")).then_some(())?;
        let commands = match self.first_look.filter(|_| !looked.replace(true)) {
            Some(first) => vec![first],
            None => existing.clone(),
        };
        Some(
            commands
                .iter()
                .map(|command| render(format, "7", "33", command, 0))
                .collect(),
        )
    }
}

/// The value after `flag` in `args`.
fn option<'a>(args: &[&'a str], flag: &str) -> Option<&'a str> {
    args.iter()
        .position(|arg| *arg == flag)
        .and_then(|at| args.get(at + 1).copied())
}

/// `format` as psmux would print it for one pane.
fn render(format: &str, window: &str, pane: &str, command: &str, cursor: u32) -> String {
    format
        .replace("#{session_name}", "main")
        .replace("#{window_index}", window)
        .replace("#{pane_index}", pane)
        .replace("#{pane_current_command}", command)
        .replace("#{cursor_x}", &cursor.to_string())
        .replace("#{pane_id}", "%1")
        + "\n"
}

fn pane(cwd: &str, session_id: Option<&str>) -> Pane {
    Pane {
        index: 0,
        cwd: cwd.to_owned(),
        session_id: session_id.map(str::to_owned),
    }
}

fn window(name: &str, layout: &str, active: bool, panes: Vec<Pane>) -> Window {
    Window {
        index: 0,
        name: name.to_owned(),
        active,
        layout: layout.to_owned(),
        panes,
    }
}

/// A layout of one session, "main", holding `windows`.
fn main_session(windows: Vec<Window>) -> Layout {
    Layout {
        namespace: "default".to_owned(),
        saved: None,
        server_pid: None,
        sessions: vec![Session {
            name: "main".to_owned(),
            windows,
        }],
    }
}

/// A layout of one window named `name` holding one pane in /repo.
fn one_pane(name: &str, session_id: Option<&str>) -> Layout {
    main_session(vec![window(
        name,
        "L",
        true,
        vec![pane("/repo", session_id)],
    )])
}

/// Restores `layout` on `psmux`, giving up on a pane after a second, and
/// returns the server to assert on.
fn restored(
    psmux: Psmux,
    layout: &Layout,
) -> FakeServer<impl Fn(&[&str]) -> Option<String> + use<>> {
    let server = psmux.server();
    restore(
        &server,
        &FakeClock::default(),
        layout,
        Duration::from_secs(1),
    );
    server
}

/// The format a creation command asks psmux to report its `window.pane` in.
const CREATED: &str = "#{window_index}.#{pane_index}";
