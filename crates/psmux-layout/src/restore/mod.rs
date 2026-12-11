//! Rebuilding a saved layout, then resuming each pane's conversation with
//! `claude --resume <id>`. A new server numbers panes from %0, so a restored
//! pane's own lookup never matches its record, and `--continue` picks the
//! wrong conversation once two panes share a directory.
//!
//! Every index used is the one psmux reports for what it just created
//! (`-P -F`), never the saved one, which describes a server that is gone.
//!
//! The session psmux creates at boot carries the saved session's name and
//! exists before the restore starts, so it is adopted rather than skipped. A
//! session with more than one pane, or a pane not idle at its shell, is
//! someone's work and is left alone.
//!
//! Every pane is created before any is waited on, and one `list-panes -a`
//! per poll watches them all. Nothing is typed into a pane until its prompt
//! is drawn, idle at its shell with the cursor past column 0, since keys
//! sent earlier are lost. Each pane gets one line, `cd` and `claude
//! --resume` joined.

use crate::layout::{Layout, Pane, Window};
use crate::server::Server;
use std::cell::OnceCell;
use std::time::Duration;

/// How often a wait asks the server again.
pub const POLL_INTERVAL: Duration = Duration::from_millis(500);

/// How long a pane is waited on, to sit idle as the boot placeholder or to
/// draw its prompt, before it is given up on.
pub const IDLE_TIMEOUT: Duration = Duration::from_mins(2);

/// What a look at an existing session lists for each pane.
const LOOK_FORMAT: &str = "#{pane_current_command} #{window_index}.#{pane_index}";

/// What a poll for ready panes lists for every pane on the server.
const READY_FORMAT: &str =
    "#{session_name}:#{window_index}.#{pane_index} #{pane_current_command} #{cursor_x}";

/// Time as the restore measures it, so its waits can run without waiting.
pub trait Clock {
    /// Time since some fixed point.
    fn now(&self) -> Duration;
    fn sleep(&self, duration: Duration);
}

/// Rebuilds `layout` on `server`, giving up on a pane after `idle_timeout`.
pub fn restore(server: &impl Server, clock: &impl Clock, layout: &Layout, idle_timeout: Duration) {
    let mut restore = Restore {
        server,
        clock,
        idle_timeout,
        shell: OnceCell::new(),
        lines: Vec::new(),
    };
    for session in &layout.sessions {
        restore.session(&session.name, &session.windows);
    }
    restore.type_when_ready();
}

/// The bare name `#{pane_current_command}` reports for `default-shell`:
/// `pwsh` for `C:\...\pwsh.exe`.
#[must_use]
pub fn shell_name(default_shell: &str) -> Option<String> {
    let file = default_shell.trim().rsplit(['/', '\\']).next()?;
    let stem = file
        .len()
        .checked_sub(4)
        .filter(|&at| {
            file.get(at..)
                .is_some_and(|ext| ext.eq_ignore_ascii_case(".exe"))
        })
        .map_or(file, |at| &file[..at]);
    (!stem.is_empty()).then(|| stem.to_owned())
}

/// An answer that may not be in yet.
#[cfg_attr(test, derive(Debug, PartialEq, Eq))]
enum Poll<T> {
    Done(Option<T>),
    Pending,
}

/// What one look at an existing session, as `LOOK_FORMAT` lists it, says
/// about it as the boot placeholder: its `window.pane` once its single pane
/// sits idle at `shell`, nothing for a session holding a second pane, and
/// not yet for a lone pane running anything else.
fn look(listed: Option<&str>, shell: &str) -> Poll<String> {
    let Some(listed) = listed else {
        return Poll::Done(None);
    };
    let lines: Vec<&str> = listed
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let [line] = lines[..] else {
        return Poll::Done(None);
    };
    line.rsplit_once(' ')
        .filter(|(command, _)| *command == shell)
        .map_or(Poll::Pending, |(_, pane)| Poll::Done(Some(pane.to_owned())))
}

/// The pane a `READY_FORMAT` line names, if it is idle at `shell` with its
/// prompt drawn.
fn ready_target<'a>(line: &'a str, shell: &str) -> Option<&'a str> {
    let (rest, cursor) = line.trim().rsplit_once(' ')?;
    let (target, command) = rest.rsplit_once(' ')?;
    (command == shell && cursor.parse::<u32>().is_ok_and(|cursor| cursor > 0)).then_some(target)
}

/// The window index in a `window.pane` psmux reported.
fn window_of(created: &str) -> &str {
    created.split('.').next().unwrap_or_default()
}

/// The line that resumes `pane`'s conversation, if it recorded one.
fn resume(pane: &Pane) -> Option<String> {
    pane.session_id
        .as_ref()
        .map(|id| format!("claude --resume {id}"))
}

/// The line that sends the adopted placeholder pane to `pane`'s directory
/// and resumes its conversation there. The directory is single-quoted for
/// pwsh, which reads a doubled quote inside as one.
fn adopted_keys(pane: &Pane) -> String {
    let cd = format!("cd '{}'", pane.cwd.replace('\'', "''"));
    match resume(pane) {
        Some(resume) => format!("{cd}; {resume}"),
        None => cd,
    }
}

/// The command that creates `window` with its first pane in `cwd`: the
/// session itself for its `first` window, and a new window in it after.
fn creation_args<'a>(
    session: &'a str,
    window: &'a Window,
    cwd: &'a str,
    first: bool,
) -> Vec<&'a str> {
    let verb: &[&str] = if first {
        &["new-session", "-d", "-s"]
    } else {
        &["new-window", "-t"]
    };
    let rest = [
        session,
        "-n",
        &window.name,
        "-c",
        cwd,
        "-P",
        "-F",
        "#{window_index}.#{pane_index}",
    ];
    verb.iter().copied().chain(rest).collect()
}

/// The first line of what `server` printed for `args`, trimmed.
fn ask(server: &impl Server, args: &[&str]) -> Option<String> {
    server
        .run(args)
        .and_then(|out| out.lines().next().map(|line| line.trim().to_owned()))
        .filter(|line| !line.is_empty())
}

/// A line to type into a pane once its shell is reading.
struct Line {
    target: String,
    keys: String,
}

/// What a session of the same name already on the server is to the restore.
enum Existing {
    Absent,
    /// The boot placeholder, with its pane's `window.pane`.
    Placeholder(String),
    /// Someone's work, a session an earlier restore built included.
    Occupied,
}

/// What restoring one layout has learned and has yet to do.
struct Restore<'a, S, C> {
    server: &'a S,
    clock: &'a C,
    idle_timeout: Duration,
    /// The bare name of psmux's `default-shell`, asked for once there is a
    /// server to answer.
    shell: OnceCell<Option<String>>,
    lines: Vec<Line>,
}

impl<S: Server, C: Clock> Restore<'_, S, C> {
    fn shell(&self) -> Option<String> {
        self.shell
            .get_or_init(|| {
                ask(self.server, &["show-options", "-gv", "default-shell"])
                    .and_then(|shell| shell_name(&shell))
            })
            .clone()
    }

    /// Polls `check` until it answers or `idle_timeout` passes.
    fn wait<T>(&self, mut check: impl FnMut() -> Poll<T>) -> Option<T> {
        let deadline = self.clock.now() + self.idle_timeout;
        loop {
            match check() {
                Poll::Done(found) => return found,
                Poll::Pending if self.clock.now() >= deadline => return None,
                Poll::Pending => self.clock.sleep(POLL_INTERVAL),
            }
        }
    }

    /// The session `name` as the server holds it. A placeholder is waited on
    /// until it sits idle at its shell: the restore can arrive while the
    /// shell is still running its profile, whose `mise activate` was the
    /// foreground process 1.5s into a live boot, and the pane count alone
    /// can't tell the placeholder from a pane the user started Claude in
    /// while the restore was on its way.
    fn existing(&self, name: &str) -> Existing {
        let listed = |format| {
            self.server
                .run(&["list-panes", "-s", "-t", name, "-F", format])
        };
        if listed("#{pane_id}").is_none() {
            return Existing::Absent;
        }
        let Some(shell) = self.shell() else {
            return Existing::Occupied;
        };
        self.wait(|| look(listed(LOOK_FORMAT).as_deref(), &shell))
            .map_or(Existing::Occupied, Existing::Placeholder)
    }

    /// Rebuilds the session `name`, adopting the boot placeholder and leaving
    /// anything else already there alone, since writing into it would
    /// duplicate every pane and type `cd` into a shell someone is using.
    fn session(&mut self, name: &str, windows: &[Window]) {
        let mut adopted = match self.existing(name) {
            Existing::Absent => None,
            Existing::Placeholder(pane) => Some(pane),
            Existing::Occupied => return,
        };
        let active = windows
            .iter()
            .enumerate()
            .filter_map(|(position, window)| {
                let index = self.window(name, window, position == 0, adopted.take())?;
                window.active.then_some(index)
            })
            .last();
        if windows.len() > 1
            && let Some(active) = active
        {
            /* Selected once every window exists, since `new-window` switches
             * to what it creates and would undo an earlier selection. */
            self.server
                .run(&["select-window", "-t", &format!("{name}:{active}")]);
        }
    }

    /// Creates `window` in `session`, or in the `adopted` placeholder pane,
    /// and returns the index psmux gave it.
    fn window(
        &mut self,
        session: &str,
        window: &Window,
        first: bool,
        adopted: Option<String>,
    ) -> Option<String> {
        let (head, rest) = window.panes.split_first()?;
        let created = match adopted {
            Some(created) => self.adopt(session, window, head, created),
            None => self.create(session, window, head, first)?,
        };
        let target = format!("{session}:{}", window_of(&created));
        self.split(&target, rest);
        /* One pane fills its window whatever the string says, and a psmux
         * call costs the restore 400-800ms. */
        if !rest.is_empty() {
            self.server
                .run(&["select-layout", "-t", &target, &window.layout]);
        }
        Some(window_of(&created).to_owned())
    }

    /// Takes over the boot placeholder's pane `created` for `window`, and
    /// returns it. The placeholder's shell started wherever psmux put it, and
    /// `claude --resume` finds a conversation only from the directory that
    /// recorded it, so the pane is sent to `head`'s directory first; every
    /// other pane is born in its own (`-c`).
    fn adopt(&mut self, session: &str, window: &Window, head: &Pane, created: String) -> String {
        self.server.run(&[
            "rename-window",
            "-t",
            &format!("{session}:{}", window_of(&created)),
            &window.name,
        ]);
        self.lines.push(Line {
            target: format!("{session}:{created}"),
            keys: adopted_keys(head),
        });
        created
    }

    /// Creates `window` with its first pane `head`, and returns the
    /// `window.pane` psmux reported for it.
    fn create(
        &mut self,
        session: &str,
        window: &Window,
        head: &Pane,
        first: bool,
    ) -> Option<String> {
        let created = ask(
            self.server,
            &creation_args(session, window, &head.cwd, first),
        )?;
        self.queue_resume(&format!("{session}:{created}"), head);
        Some(created)
    }

    /// Splits a pane into the window `target` for each of `panes`, each in
    /// its own directory.
    fn split(&mut self, target: &str, panes: &[Pane]) {
        for pane in panes {
            let args = [
                "split-window",
                "-t",
                target,
                "-c",
                &pane.cwd,
                "-P",
                "-F",
                "#{pane_index}",
            ];
            if let Some(created) = ask(self.server, &args) {
                self.queue_resume(&format!("{target}.{created}"), pane);
            }
        }
    }

    fn queue_resume(&mut self, target: &str, pane: &Pane) {
        if let Some(keys) = resume(pane) {
            self.lines.push(Line {
                target: target.to_owned(),
                keys,
            });
        }
    }

    /// Types every queued line as its pane becomes ready, watching all of
    /// them with one `list-panes -a` per poll. A pane where the user started
    /// something else meanwhile is left alone.
    fn type_when_ready(&mut self) {
        let mut waiting = std::mem::take(&mut self.lines);
        if waiting.is_empty() {
            return;
        }
        let Some(shell) = self.shell() else {
            return;
        };
        self.wait(|| {
            waiting = self.type_ready(std::mem::take(&mut waiting), &shell);
            if waiting.is_empty() {
                Poll::Done(Some(()))
            } else {
                Poll::Pending
            }
        });
    }

    /// Types each of `waiting` whose pane sits idle at `shell` with its
    /// prompt drawn, and returns the rest.
    fn type_ready(&self, waiting: Vec<Line>, shell: &str) -> Vec<Line> {
        let listed = self
            .server
            .run(&["list-panes", "-a", "-F", READY_FORMAT])
            .unwrap_or_default();
        let ready: Vec<&str> = listed
            .lines()
            .filter_map(|line| ready_target(line, shell))
            .collect();
        let (now, later): (Vec<Line>, Vec<Line>) = waiting
            .into_iter()
            .partition(|line| ready.contains(&line.target.as_str()));
        for line in now {
            self.server
                .run(&["send-keys", "-t", &line.target, &line.keys, "Enter"]);
        }
        later
    }
}

#[cfg(test)]
mod tests;
