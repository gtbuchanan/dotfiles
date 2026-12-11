//! Reading a server into a [`Layout`], and keeping what was read.

use crate::layout::{Pane, Session, Window};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::SystemTime;

/// What `list-panes -a` prints for each pane: one row of tab-separated
/// fields, the cwd last so a tab inside it survives.
pub const ROW_FORMAT: &str = "#{pane_id}\t#{session_name}\t#{window_index}\t#{window_name}\t#{window_active}\t#{window_layout}\t#{pane_index}\t#{pane_current_path}";

/// How long a layout stays in the history, matching how long pane-session
/// keeps a record.
pub const RETENTION: std::time::Duration = std::time::Duration::from_hours(30 * 24);

/// How many of the newest layouts the history keeps however old they are.
pub const MIN_KEPT: usize = 5;

/// The server pid in `$TMUX`, which is `<socket>,<server pid>,<session id>`.
#[must_use]
pub fn server_pid(tmux: &str) -> Option<String> {
    tmux.split(',')
        .nth(1)
        .filter(|pid| !pid.is_empty())
        .map(str::to_owned)
}

/// One `list-panes` row.
struct Row<'a> {
    pane_id: &'a str,
    session: &'a str,
    window_index: u32,
    window_name: &'a str,
    window_active: bool,
    window_layout: &'a str,
    pane_index: u32,
    cwd: String,
}

fn row(line: &str) -> Option<Row<'_>> {
    let mut fields = line.strip_suffix('\r').unwrap_or(line).split('\t');
    let pane_id = fields.next().filter(|id| !id.is_empty())?;
    let session = fields.next()?;
    let window_index = fields.next()?.parse().ok()?;
    let window_name = fields.next()?;
    let window_active = fields.next()? == "1";
    let window_layout = fields.next()?;
    let pane_index = fields.next()?.parse().ok()?;
    let cwd = fields.collect::<Vec<_>>().join("\t");
    Some(Row {
        pane_id,
        session,
        window_index,
        window_name,
        window_active,
        window_layout,
        pane_index,
        cwd,
    })
}

/// The sessions `rows` describe, each pane carrying the agent session
/// `session_id` finds for its pane id. Sessions are sorted by name, and
/// windows and panes by index. A row that is malformed, with too few fields
/// or an index that isn't a number, is dropped on its own.
#[must_use]
pub fn sessions(rows: &str, session_id: impl Fn(&str) -> Option<String>) -> Vec<Session> {
    let mut grouped: BTreeMap<&str, BTreeMap<u32, Vec<Row>>> = BTreeMap::new();
    for row in rows.lines().filter_map(row) {
        grouped
            .entry(row.session)
            .or_default()
            .entry(row.window_index)
            .or_default()
            .push(row);
    }
    grouped
        .into_iter()
        .map(|(name, windows)| Session {
            name: name.to_owned(),
            windows: windows
                .into_iter()
                .map(|(index, rows)| window(index, rows, &session_id))
                .collect(),
        })
        .collect()
}

/// The window `rows` describe, named and laid out as its first row says.
fn window(index: u32, mut rows: Vec<Row>, session_id: impl Fn(&str) -> Option<String>) -> Window {
    rows.sort_by_key(|row| row.pane_index);
    let first = &rows[0];
    Window {
        index,
        name: first.window_name.to_owned(),
        active: first.window_active,
        layout: first.window_layout.to_owned(),
        panes: rows
            .iter()
            .map(|row| Pane {
                index: row.pane_index,
                cwd: row.cwd.clone(),
                session_id: session_id(row.pane_id),
            })
            .collect(),
    }
}

/// The name a layout saved at `now` by process `pid` takes in the history.
/// A `SessionEnd` and the `SessionStart` replacing it land together, and the
/// lock holder takes the second right after the first, so a name of only
/// the second would lose one of the pair: names carry the millisecond, and
/// the pid for saves from separate processes. Names lead with the time, so
/// they sort oldest first, after the ones the shell script named to the
/// second.
#[must_use]
pub fn history_name(now: SystemTime, pid: u32) -> String {
    let stamp = humantime::format_rfc3339_millis(now).to_string();
    let digits: String = stamp.chars().filter(char::is_ascii_digit).collect();
    let (date, rest) = digits.split_at(8.min(digits.len()));
    let (time, millis) = rest.split_at(6.min(rest.len()));
    format!("layout-{date}-{time}.{millis}-{pid}.json")
}

/// Whether `name` is one the history gives a layout. Nothing else in the
/// directory is ever swept.
#[must_use]
pub fn is_history_entry(name: &str) -> bool {
    name.starts_with("layout-")
        && std::path::Path::new(name)
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("json"))
}

/// Which of the history's `entries`, sorted oldest first with each one's
/// modification time, to delete: those modified before `cutoff`, except the
/// newest [`MIN_KEPT`]. A machine left alone past the window would otherwise
/// have its whole history swept on the next boot, the one moment it is
/// wanted. An entry whose time can't be read is kept, since this runs
/// unattended against a directory under the user's home.
#[must_use]
pub fn swept(entries: &[(PathBuf, Option<SystemTime>)], cutoff: SystemTime) -> Vec<PathBuf> {
    let sweepable = entries.len().saturating_sub(MIN_KEPT);
    entries[..sweepable]
        .iter()
        .filter(|(_, modified)| modified.is_some_and(|modified| modified < cutoff))
        .map(|(path, _)| path.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{history_name, is_history_entry, server_pid, sessions, swept};
    use std::path::PathBuf;
    use std::time::{Duration, SystemTime};

    const ID: &str = "11111111-2222-3333-4444-555555555555";

    const ROWS: &str = "%3\tmain\t0\tshell\t1\tlayout-a\t0\t/repo\n\
                        %4\tmain\t0\tshell\t1\tlayout-a\t1\t/repo\n\
                        %5\tside\t1\teditor\t0\tlayout-b\t0\t/other\n";

    fn none(_: &str) -> Option<String> {
        None
    }

    #[test]
    fn reads_the_server_pid_from_tmux() {
        assert_eq!(
            server_pid("/tmp/psmux-1/default,60648,0").as_deref(),
            Some("60648")
        );
    }

    #[test]
    fn reads_no_server_pid_from_a_socket_alone() {
        assert_eq!(server_pid("/tmp/psmux-1/default"), None);
    }

    #[test]
    fn groups_panes_into_their_sessions() {
        let names: Vec<_> = sessions(ROWS, none)
            .into_iter()
            .map(|session| session.name)
            .collect();
        assert_eq!(names, ["main", "side"]);
    }

    #[test]
    fn groups_a_windows_panes_into_it() {
        assert_eq!(sessions(ROWS, none)[0].windows[0].panes.len(), 2);
    }

    #[test]
    fn carries_the_window_layout_through() {
        assert_eq!(sessions(ROWS, none)[0].windows[0].layout, "layout-a");
    }

    #[test]
    fn carries_an_active_window_through() {
        assert!(sessions(ROWS, none)[0].windows[0].active);
    }

    #[test]
    fn carries_an_inactive_window_through() {
        assert!(!sessions(ROWS, none)[1].windows[0].active);
    }

    #[test]
    fn carries_the_window_name_through() {
        assert_eq!(sessions(ROWS, none)[1].windows[0].name, "editor");
    }

    #[test]
    fn gives_a_pane_the_session_its_record_names() {
        let found = sessions(ROWS, |pane| (pane == "%3").then(|| ID.to_owned()));
        assert_eq!(found[0].windows[0].panes[0].session_id.as_deref(), Some(ID));
    }

    #[test]
    fn gives_a_pane_without_a_record_no_session() {
        let found = sessions(ROWS, |pane| (pane == "%3").then(|| ID.to_owned()));
        assert_eq!(found[0].windows[0].panes[1].session_id, None);
    }

    #[test]
    fn sorts_windows_by_index() {
        let rows = "%1\tmain\t5\tlate\t0\tL\t0\t/a\n%2\tmain\t0\tearly\t1\tL\t0\t/b\n";
        let names: Vec<_> = sessions(rows, none)[0]
            .windows
            .iter()
            .map(|window| window.name.clone())
            .collect();
        assert_eq!(names, ["early", "late"]);
    }

    #[test]
    fn sorts_panes_by_index() {
        let rows = "%1\tmain\t0\tw\t1\tL\t7\t/late\n%2\tmain\t0\tw\t1\tL\t0\t/early\n";
        let cwds: Vec<_> = sessions(rows, none)[0].windows[0]
            .panes
            .iter()
            .map(|pane| pane.cwd.clone())
            .collect();
        assert_eq!(cwds, ["/early", "/late"]);
    }

    #[test]
    fn keeps_a_tab_inside_a_cwd() {
        let rows = "%1\tmain\t0\tw\t1\tL\t0\t/a\tb\n";
        assert_eq!(sessions(rows, none)[0].windows[0].panes[0].cwd, "/a\tb");
    }

    #[test]
    fn drops_a_row_with_too_few_fields() {
        let rows = "%1\tmain\t0\n%2\tside\t0\tw\t1\tL\t0\t/a\n";
        assert_eq!(sessions(rows, none).len(), 1);
    }

    #[test]
    fn drops_a_row_with_an_index_that_is_not_a_number() {
        let rows = "%1\tmain\tx\tw\t1\tL\t0\t/a\n%2\tside\t0\tw\t1\tL\t0\t/a\n";
        assert_eq!(sessions(rows, none).len(), 1);
    }

    #[test]
    fn strips_a_carriage_return_from_a_rows_cwd() {
        let rows = "%1\tmain\t0\tw\t1\tL\t0\t/a\r\n";
        assert_eq!(sessions(rows, none)[0].windows[0].panes[0].cwd, "/a");
    }

    #[test]
    fn reads_no_sessions_from_no_rows() {
        assert_eq!(sessions("", none), []);
    }

    #[test]
    fn names_a_history_entry_for_its_time_and_writer() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_millis(1_796_840_265_500);
        assert_eq!(history_name(now, 42), "layout-20261209-181745.500-42.json");
    }

    #[test]
    fn sorts_a_history_entry_after_one_the_script_named_in_the_same_second() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_796_840_265);
        assert!("layout-20261209-181745-99999.json" < history_name(now, 1).as_str());
    }

    #[test]
    fn recognises_a_history_entry() {
        assert!(is_history_entry("layout-20261209-181745-42.json"));
    }

    #[test]
    fn does_not_recognise_another_file() {
        assert!(!is_history_entry("notes.txt"));
    }

    fn history(count: usize, time: Option<SystemTime>) -> Vec<(PathBuf, Option<SystemTime>)> {
        (1..=count)
            .map(|i| (PathBuf::from(format!("layout-{i:02}.json")), time))
            .collect()
    }

    fn cutoff() -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000)
    }

    fn old() -> SystemTime {
        SystemTime::UNIX_EPOCH
    }

    #[test]
    fn sweeps_an_old_entry_past_the_newest_five() {
        assert_eq!(
            swept(&history(6, Some(old())), cutoff()),
            [PathBuf::from("layout-01.json")]
        );
    }

    #[test]
    fn keeps_the_newest_five_however_old() {
        assert_eq!(
            swept(&history(5, Some(old())), cutoff()),
            Vec::<PathBuf>::new()
        );
    }

    #[test]
    fn keeps_a_recent_entry_past_the_newest_five() {
        assert_eq!(
            swept(&history(7, Some(cutoff())), cutoff()),
            Vec::<PathBuf>::new()
        );
    }

    #[test]
    fn keeps_an_entry_whose_time_cannot_be_read() {
        assert_eq!(swept(&history(7, None), cutoff()), Vec::<PathBuf>::new());
    }
}
