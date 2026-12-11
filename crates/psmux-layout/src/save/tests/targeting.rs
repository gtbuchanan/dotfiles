//! Which server a snapshot reads, from `--namespace` or `$TMUX`.

use super::named_server;
use crate::save::{Target, target};

#[test]
fn targets_the_named_server() {
    assert_eq!(target(Some("custom"), None), Some(named_server("custom")));
}

#[test]
fn records_no_pid_for_a_named_server_inside_a_pane() {
    assert_eq!(
        target(Some("custom"), Some("/tmp/psmux-1/other,60648,0")),
        Some(named_server("custom"))
    );
}

#[test]
fn targets_the_panes_server() {
    assert_eq!(
        target(None, Some("/tmp/psmux-1/work,60648,0")),
        Some(Target {
            namespace: "work".to_owned(),
            server_pid: Some("60648".to_owned())
        })
    );
}

#[test]
fn targets_nothing_outside_a_pane_without_a_namespace() {
    assert_eq!(target(None, None), None);
}

#[test]
fn targets_nothing_from_an_empty_tmux() {
    assert_eq!(target(None, Some("")), None);
}
