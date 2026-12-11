//! What a snapshot reads from the server and the pane records, and the
//! layout it writes.

use super::{
    ID, NOW, Paths, ROWS, at, default_server, named_server, naming, reporting, sessions, silent,
};

#[test]
fn lists_every_pane_on_the_server() {
    let paths = Paths::new();
    let server = reporting(ROWS);
    paths.save(&server, &default_server(None), at(NOW));
    assert_eq!(server.calls()[0][..3], ["list-panes", "-a", "-F"]);
}

#[test]
fn writes_every_session_on_the_server() {
    let paths = Paths::new();
    paths.save(&reporting(ROWS), &default_server(None), at(NOW));
    assert_eq!(sessions(&paths.read().unwrap()), ["main", "side"]);
}

#[test]
fn writes_the_namespace() {
    let paths = Paths::new();
    paths.save(&reporting(ROWS), &named_server("custom"), at(NOW));
    assert_eq!(paths.read().unwrap().namespace, "custom");
}

#[test]
fn writes_the_server_pid() {
    let paths = Paths::new();
    paths.save(&reporting(ROWS), &default_server(Some("60648")), at(NOW));
    assert_eq!(paths.read().unwrap().server_pid.as_deref(), Some("60648"));
}

#[test]
fn writes_a_null_server_pid_when_none_is_known() {
    let paths = Paths::new();
    paths.save(&reporting(ROWS), &default_server(None), at(NOW));
    let text = std::fs::read_to_string(paths.layout()).unwrap();
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(json["serverPid"], serde_json::Value::Null);
}

#[test]
fn writes_when_it_was_saved() {
    let paths = Paths::new();
    paths.save(&reporting(ROWS), &default_server(None), at(NOW));
    assert_eq!(
        paths.read().unwrap().saved.as_deref(),
        Some("2026-12-09T18:17:45Z")
    );
}

#[test]
fn gives_a_pane_the_session_its_record_names() {
    let paths = Paths::new();
    paths.plant("default-_3.json", &format!(r#"{{"sessionId":"{ID}"}}"#));
    paths.save(&reporting(ROWS), &default_server(None), at(NOW));
    let layout = paths.read().unwrap();
    assert_eq!(
        layout.sessions[0].windows[0].panes[0].session_id.as_deref(),
        Some(ID)
    );
}

#[test]
fn reads_a_panes_record_under_its_servers_namespace() {
    let paths = Paths::new();
    paths.plant("work-_3.json", &format!(r#"{{"sessionId":"{ID}"}}"#));
    paths.save(&reporting(ROWS), &named_server("work"), at(NOW));
    let layout = paths.read().unwrap();
    assert_eq!(
        layout.sessions[0].windows[0].panes[0].session_id.as_deref(),
        Some(ID)
    );
}

#[test]
fn gives_a_pane_with_a_corrupt_record_no_session() {
    let paths = Paths::new();
    paths.plant("default-_4.json", "{not json");
    paths.save(&reporting(ROWS), &default_server(None), at(NOW));
    let layout = paths.read().unwrap();
    assert_eq!(layout.sessions[0].windows[0].panes[1].session_id, None);
}

#[test]
fn gives_a_pane_whose_record_names_an_empty_session_none() {
    let paths = Paths::new();
    paths.plant("default-_3.json", r#"{"sessionId":""}"#);
    paths.save(&reporting(ROWS), &default_server(None), at(NOW));
    let layout = paths.read().unwrap();
    assert_eq!(layout.sessions[0].windows[0].panes[0].session_id, None);
}

#[test]
fn writes_nothing_when_the_server_reports_no_panes() {
    let paths = Paths::new();
    paths.save(&reporting(""), &default_server(None), at(NOW));
    assert!(!paths.layout().exists());
}

#[test]
fn writes_nothing_when_the_server_does_not_answer() {
    let paths = Paths::new();
    paths.save(&silent(), &default_server(None), at(NOW));
    assert!(!paths.layout().exists());
}

#[test]
fn replaces_the_previous_layout() {
    let paths = Paths::new();
    paths.save(&naming("before"), &default_server(None), at(NOW));
    paths.save(&naming("after"), &default_server(None), at(NOW + 1));
    assert_eq!(sessions(&paths.read().unwrap()), ["after"]);
}
