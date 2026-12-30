//! Runs the built `dsc-symlink-list` against a real source directory and a
//! real directory of links, both in a temporary directory. A child of the
//! source qualifies by holding `SKILL.md`, as the agent-skills instance asks.

use dotfiles_symlink::Found;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use tempfile::TempDir;

/// A source directory and the directory of links the instance keeps.
struct Fixture {
    _root: TempDir,
    source: PathBuf,
    path: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("skills");
        let path = root.path().join("agents");
        fs::create_dir_all(&source).unwrap();
        Self {
            _root: root,
            source,
            path,
        }
    }

    /// Adds a child of the source, holding `SKILL.md` when `qualifies`.
    fn child(&self, name: &str, qualifies: bool) {
        let dir = self.source.join(name);
        fs::create_dir_all(&dir).unwrap();
        if qualifies {
            fs::write(dir.join("SKILL.md"), "# skill\n").unwrap();
        }
    }

    fn entry(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }

    fn found(&self, name: &str) -> Found {
        dotfiles_symlink::find(&self.entry(name)).unwrap()
    }

    /// The instance, as JSON, with `marker` when given.
    fn instance(&self, marker: Option<&str>) -> String {
        let mut instance = serde_json::json!({ "source": self.source, "path": self.path });
        if let Some(marker) = marker {
            instance["marker"] = marker.into();
        }
        instance.to_string()
    }

    fn run(&self, operation: &str, marker: Option<&str>) -> Output {
        Command::new(env!("CARGO_BIN_EXE_dsc-symlink-list"))
            .args([operation, "--input", &self.instance(marker)])
            .output()
            .unwrap()
    }

    fn set(&self) -> Output {
        self.run("set", Some("SKILL.md"))
    }

    /// The reported state's `key`.
    fn reported(&self, operation: &str, key: &str) -> serde_json::Value {
        let output = self.run(operation, Some("SKILL.md"));
        let state: serde_json::Value = serde_json::from_slice(&output.stdout)
            .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&output.stderr)));
        state[key].clone()
    }
}

fn linked_to(fixture: &Fixture, name: &str) -> Found {
    Found::Symlink(fixture.source.join(name))
}

#[test]
fn links_each_child_holding_the_marker() {
    let fixture = Fixture::new();
    fixture.child("deploy", true);

    let output = fixture.set();

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fixture.found("deploy"), linked_to(&fixture, "deploy"));
}

#[test]
fn leaves_a_child_without_the_marker_unlinked() {
    let fixture = Fixture::new();
    fixture.child("notes", false);

    let _ = fixture.set();

    assert_eq!(fixture.found("notes"), Found::Missing);
}

#[test]
fn links_every_child_directory_without_a_marker() {
    let fixture = Fixture::new();
    fixture.child("notes", false);

    let _ = fixture.run("set", None);

    assert_eq!(fixture.found("notes"), linked_to(&fixture, "notes"));
}

#[test]
fn reports_an_unlinked_child_out_of_its_desired_state() {
    let fixture = Fixture::new();
    fixture.child("deploy", true);

    assert_eq!(fixture.reported("test", "_inDesiredState"), false);
}

#[test]
fn names_an_unlinked_child_as_missing() {
    let fixture = Fixture::new();
    fixture.child("deploy", true);

    assert_eq!(
        fixture.reported("get", "missing"),
        serde_json::json!(["deploy"])
    );
}

#[test]
fn reports_a_set_directory_in_its_desired_state() {
    let fixture = Fixture::new();
    fixture.child("deploy", true);
    let _ = fixture.set();

    assert_eq!(fixture.reported("test", "_inDesiredState"), true);
}

#[test]
fn removes_an_owned_link_whose_child_is_gone() {
    let fixture = Fixture::new();
    fixture.child("retired", true);
    let _ = fixture.set();
    assert_eq!(fixture.found("retired"), linked_to(&fixture, "retired"));
    fs::remove_dir_all(fixture.source.join("retired")).unwrap();

    let _ = fixture.set();

    assert_eq!(fixture.found("retired"), Found::Missing);
}

#[test]
fn keeps_a_link_pointing_outside_the_source() {
    let fixture = Fixture::new();
    let elsewhere = fixture.source.parent().unwrap().join("mise-skill");
    fs::create_dir_all(&elsewhere).unwrap();
    dotfiles_symlink::create(&fixture.entry("mise"), &elsewhere).unwrap();

    let _ = fixture.set();

    assert_eq!(fixture.found("mise"), Found::Symlink(elsewhere));
}

#[test]
fn removes_owned_links_once_the_source_is_gone() {
    let fixture = Fixture::new();
    fixture.child("deploy", true);
    let _ = fixture.set();
    assert_eq!(fixture.found("deploy"), linked_to(&fixture, "deploy"));
    fs::remove_dir_all(&fixture.source).unwrap();

    let output = fixture.set();

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fixture.found("deploy"), Found::Missing);
}

#[test]
fn leaves_a_directory_at_a_childs_name() {
    let fixture = Fixture::new();
    fixture.child("deploy", true);
    fs::create_dir_all(fixture.entry("deploy")).unwrap();

    let _ = fixture.set();

    assert_eq!(fixture.found("deploy"), Found::Other);
}

#[test]
fn warns_of_a_child_whose_name_is_taken() {
    let fixture = Fixture::new();
    fixture.child("deploy", true);
    fs::create_dir_all(fixture.entry("deploy")).unwrap();

    let output = fixture.set();

    assert!(output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    let warning: serde_json::Value =
        serde_json::from_str(stderr.lines().next().unwrap_or_default())
            .unwrap_or_else(|error| panic!("{error}: {stderr}"));
    assert_eq!(
        warning["warn"].as_str(),
        Some(
            format!(
                "dsc-symlink-list: left {} alone: it isn't a link into {}",
                fixture.entry("deploy").display(),
                fixture.source.display()
            )
            .as_str()
        ),
        "{stderr}"
    );
}

/* dsc labels a resource's JSON line with only its process ID. */
#[test]
fn names_itself_in_a_warning() {
    let fixture = Fixture::new();
    fixture.child("deploy", true);
    fs::create_dir_all(fixture.entry("deploy")).unwrap();

    let output = fixture.set();

    let stderr = String::from_utf8_lossy(&output.stderr);
    let warning: serde_json::Value =
        serde_json::from_str(stderr.lines().next().unwrap_or_default())
            .unwrap_or_else(|error| panic!("{error}: {stderr}"));
    assert!(
        warning["warn"]
            .as_str()
            .is_some_and(|message| message.starts_with("dsc-symlink-list: ")),
        "{stderr}"
    );
}

/* What the resource can't fix doesn't hold it out of its desired state, or
 * every apply would rerun set for nothing. */
#[test]
fn reports_a_taken_name_in_its_desired_state() {
    let fixture = Fixture::new();
    fixture.child("deploy", true);
    fs::create_dir_all(fixture.entry("deploy")).unwrap();

    assert_eq!(fixture.reported("test", "_inDesiredState"), true);
}

#[test]
fn is_in_its_desired_state_without_a_source() {
    let fixture = Fixture::new();
    fs::remove_dir_all(&fixture.source).unwrap();

    assert_eq!(fixture.reported("test", "_inDesiredState"), true);
}

/// The links a set leaves behind name their children by absolute path, so
/// they survive the working directory dsc runs from.
#[test]
fn writes_absolute_targets() {
    let fixture = Fixture::new();
    fixture.child("deploy", true);

    let _ = fixture.set();

    let Found::Symlink(target) = fixture.found("deploy") else {
        panic!("no link");
    };
    assert!(Path::new(&target).is_absolute());
}

#[test]
fn reports_a_directory_of_links_it_cannot_read() {
    let fixture = Fixture::new();
    fs::write(&fixture.path, "").unwrap();

    let output = fixture.set();

    let stderr = String::from_utf8_lossy(&output.stderr);
    let prefix = format!(
        "dsc-symlink-list: couldn't read {}: ",
        fixture.path.display()
    );
    assert!(
        stderr
            .lines()
            .last()
            .is_some_and(|line| line.starts_with(&prefix)),
        "{stderr}"
    );
}

#[test]
fn prints_its_manifest() {
    let output = Command::new(env!("CARGO_BIN_EXE_dsc-symlink-list"))
        .arg("manifest")
        .output()
        .expect("dsc-symlink-list run");
    let manifest: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("the manifest as JSON");
    // The crate's version is redacted so a release doesn't rewrite the snapshot.
    insta::assert_json_snapshot!(manifest, {".version" => "[version]"});
}
