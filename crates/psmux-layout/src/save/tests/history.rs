//! The dated copies a snapshot keeps beside the layout, and their sweep.

use super::{NOW, Paths, ROWS, age, at, default_server, naming, reporting, sessions};
use crate::layout::Layout;
use std::time::Duration;

#[test]
fn keeps_every_layout_in_the_history() {
    let paths = Paths::new();
    paths.save(&naming("before"), &default_server(Some("1111")), at(NOW));
    paths.save(
        &naming("after"),
        &default_server(Some("2222")),
        at(NOW + 60),
    );
    assert_eq!(paths.history_entries().len(), 2);
}

#[test]
fn keeps_the_layout_before_a_reboot_in_the_history() {
    let paths = Paths::new();
    paths.save(&naming("before"), &default_server(Some("1111")), at(NOW));
    paths.save(
        &naming("after"),
        &default_server(Some("2222")),
        at(NOW + 60),
    );
    let first = std::fs::read_to_string(&paths.history_entries()[0]).unwrap();
    let first: Layout = serde_json::from_str(&first).unwrap();
    assert_eq!(sessions(&first), ["before"]);
}

#[test]
fn adds_no_history_entry_for_a_layout_identical_to_the_last() {
    let paths = Paths::new();
    for minutes in 0..3 {
        paths.save(
            &naming("same"),
            &default_server(Some("1111")),
            at(NOW + minutes * 60),
        );
    }
    assert_eq!(paths.history_entries().len(), 1);
}

#[test]
fn adds_no_history_entry_for_a_save_differing_only_in_who_took_it() {
    let paths = Paths::new();
    paths.save(&naming("same"), &default_server(Some("1111")), at(NOW));
    paths.save(&naming("same"), &default_server(None), at(NOW + 60));
    assert_eq!(paths.history_entries().len(), 1);
}

#[test]
fn keeps_both_of_two_different_saves_in_one_second() {
    let paths = Paths::new();
    let now = at(NOW);
    paths.save(&naming("before"), &default_server(None), now);
    paths.save(
        &naming("after"),
        &default_server(None),
        now + Duration::from_millis(1),
    );
    assert_eq!(paths.history_entries().len(), 2);
}

#[test]
fn sweeps_a_layout_past_the_retention_window() {
    let paths = Paths::new();
    paths.plant_history(6, at(0));
    paths.save(&reporting(ROWS), &default_server(None), at(NOW));
    assert!(
        !paths
            .history()
            .join("layout-20000101-000000-0.json")
            .exists()
    );
}

#[test]
fn keeps_the_newest_layouts_however_old() {
    let paths = Paths::new();
    paths.plant_history(3, at(0));
    paths.save(&reporting(ROWS), &default_server(None), at(NOW));
    assert_eq!(paths.history_entries().len(), 4);
}

#[test]
fn keeps_layouts_inside_the_retention_window() {
    let paths = Paths::new();
    paths.plant_history(7, at(NOW - 60));
    paths.save(&reporting(ROWS), &default_server(None), at(NOW));
    assert_eq!(paths.history_entries().len(), 8);
}

#[test]
fn leaves_a_file_that_is_not_a_layout_in_the_history() {
    let paths = Paths::new();
    paths.plant_history(6, at(0));
    let notes = paths.history().join("notes.txt");
    std::fs::write(&notes, "").unwrap();
    age(&notes, at(0));
    paths.save(&reporting(ROWS), &default_server(None), at(NOW));
    assert!(notes.exists());
}
