//! Fixtures for taking a snapshot into a sandbox, against a server that
//! reports fixed rows.

mod history;
mod targeting;
mod writing;

use super::{Target, save};
use crate::fake::FakeServer;
use crate::layout::Layout;
use gtbuchanan_test_utils::Sandbox;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

const ID: &str = "11111111-2222-3333-4444-555555555555";

/// Two panes in window 0 of session "main", and one in window 1 of "side".
const ROWS: &str = "%3\tmain\t0\tshell\t1\tlayout-a\t0\t/repo\n\
                    %4\tmain\t0\tshell\t1\tlayout-a\t1\t/repo\n\
                    %5\tside\t1\teditor\t0\tlayout-b\t0\t/other\n";

const NOW: u64 = 1_796_840_265;

type Answer = Box<dyn Fn(&[&str]) -> Option<String>>;

/// A server whose `list-panes` prints `rows`.
fn reporting(rows: &str) -> FakeServer<Answer> {
    let rows = rows.to_owned();
    FakeServer::new(Box::new(move |args| {
        args.contains(&"list-panes").then(|| rows.clone())
    }))
}

/// A server holding one pane, in a session named `session`.
fn naming(session: &str) -> FakeServer<Answer> {
    reporting(&format!("%3\t{session}\t0\tshell\t1\tL\t0\t/repo\n"))
}

/// A server that answers nothing.
fn silent() -> FakeServer<Answer> {
    FakeServer::new(Box::new(|_| None))
}

fn default_server(pid: Option<&str>) -> Target {
    Target {
        namespace: "default".to_owned(),
        server_pid: pid.map(str::to_owned),
    }
}

fn named_server(namespace: &str) -> Target {
    Target {
        namespace: namespace.to_owned(),
        server_pid: None,
    }
}

fn at(seconds: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)
}

fn sessions(layout: &Layout) -> Vec<&str> {
    layout
        .sessions
        .iter()
        .map(|session| session.name.as_str())
        .collect()
}

/// Sets the modification time of the file at `path`.
fn age(path: &std::path::Path, modified: SystemTime) {
    std::fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(modified)
        .unwrap();
}

/// A sandbox holding pane records and the layout a snapshot writes.
struct Paths {
    sandbox: Sandbox,
}

impl Paths {
    fn new() -> Self {
        let sandbox = Sandbox::new();
        std::fs::create_dir_all(sandbox.root().join("panes")).unwrap();
        Self { sandbox }
    }

    fn records(&self) -> PathBuf {
        self.sandbox.root().join("panes")
    }

    fn layout(&self) -> PathBuf {
        self.sandbox.root().join("psmux/layout.json")
    }

    fn history(&self) -> PathBuf {
        self.sandbox.root().join("psmux/layouts")
    }

    fn save(&self, server: &FakeServer<Answer>, target: &Target, now: SystemTime) {
        save(server, target, &self.records(), &self.layout(), now);
    }

    fn read(&self) -> Option<Layout> {
        serde_json::from_str(&std::fs::read_to_string(self.layout()).ok()?).ok()
    }

    fn history_entries(&self) -> Vec<PathBuf> {
        let mut entries: Vec<_> = std::fs::read_dir(self.history()).map_or_else(
            |_| Vec::new(),
            |dir| dir.flatten().map(|entry| entry.path()).collect(),
        );
        entries.sort();
        entries
    }

    /// Writes the pane record `name` holding `contents`.
    fn plant(&self, name: &str, contents: &str) {
        std::fs::write(self.records().join(name), contents).unwrap();
    }

    /// Plants `count` history entries named for 2000-01-0n, modified at
    /// `modified`.
    fn plant_history(&self, count: usize, modified: SystemTime) {
        std::fs::create_dir_all(self.history()).unwrap();
        for i in 1..=count {
            let path = self
                .history()
                .join(format!("layout-200001{i:02}-000000-0.json"));
            std::fs::write(&path, "{}\n").unwrap();
            age(&path, modified);
        }
    }
}
