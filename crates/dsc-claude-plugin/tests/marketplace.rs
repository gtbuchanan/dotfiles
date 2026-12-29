//! Runs the built `dsc-claude-marketplace` against a plugin store in a
//! sandbox `CLAUDE_CONFIG_DIR`, with a native stub for `claude` on PATH that
//! counts its runs. Starting the real `claude` is what the store saves, so
//! each test states whether the resource may start it.

use gtbuchanan_test_utils::Sandbox;
use std::process::{Command, Output};

const CLAUDE: &str = "bin/claude";
const LIST: [&str; 4] = ["plugin", "marketplace", "list", "--json"];
const LISTED: &str = r#"[{"name": "lsps", "source": "github", "repo": "Owner/lsps"}]"#;
const PRESENT: &str = r#"{"name": "lsps", "repo": "Owner/lsps"}"#;

/// A sandbox whose `claude` lists no marketplace unless a test says
/// otherwise.
fn fixture() -> Sandbox {
    let sandbox = Sandbox::new();
    let _ = sandbox.answering_stub(CLAUDE, "[]");
    sandbox
}

/// Records the `lsps` marketplace in the sandbox's store, added from `repo`
/// on GitHub.
fn store(sandbox: &Sandbox, repo: &str) {
    let dir = sandbox.root().join("config/plugins");
    std::fs::create_dir_all(&dir).unwrap();
    let contents = format!(r#"{{"lsps": {{"source": {{"source": "github", "repo": "{repo}"}}}}}}"#);
    std::fs::write(dir.join("known_marketplaces.json"), contents).unwrap();
}

/// Records no marketplace in the sandbox's store.
fn empty_store(sandbox: &Sandbox) {
    let dir = sandbox.root().join("config/plugins");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("known_marketplaces.json"), "{}").unwrap();
}

/// Runs the resource's `operation` on `instance`.
fn run(sandbox: &Sandbox, operation: &str, instance: &str) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dsc-claude-marketplace"));
    command
        .args([operation, "--input", instance])
        .env("CLAUDE_CONFIG_DIR", sandbox.root().join("config"))
        .env("PATH", sandbox.path_with("bin"));
    sandbox.output(&mut command)
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// The last line `output` printed to stderr.
fn last_error(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr)
        .lines()
        .last()
        .unwrap_or_default()
        .to_owned()
}

#[test]
fn tests_a_marketplace_from_the_store_without_starting_claude() {
    let sandbox = fixture();
    store(&sandbox, "Owner/lsps");

    let _ = run(&sandbox, "test", PRESENT);

    assert_eq!(sandbox.runs(CLAUDE), 0);
}

#[test]
fn reports_a_marketplace_the_store_records_from_its_repo_as_in_its_desired_state() {
    let sandbox = fixture();
    store(&sandbox, "Owner/lsps");

    let output = run(&sandbox, "test", PRESENT);

    assert!(stdout(&output).contains(r#""_inDesiredState":true"#));
}

#[test]
fn asks_claude_where_the_store_is_missing() {
    let sandbox = fixture();
    sandbox.answer_when(CLAUDE, &LIST, LISTED);

    let output = run(&sandbox, "test", PRESENT);

    assert!(stdout(&output).contains(r#""_inDesiredState":true"#));
}

#[test]
fn sets_a_marketplace_the_store_holds_as_declared_without_starting_claude() {
    let sandbox = fixture();
    store(&sandbox, "Owner/lsps");

    let _ = run(&sandbox, "set", PRESENT);

    assert_eq!(sandbox.runs(CLAUDE), 0);
}

#[test]
fn refuses_to_replace_a_marketplace_the_store_records_from_another_repo() {
    let sandbox = fixture();
    store(&sandbox, "Fork/lsps");

    let output = run(&sandbox, "set", PRESENT);

    assert_eq!(
        last_error(&output),
        "dsc-claude-marketplace: the lsps marketplace is added from Fork/lsps, not \
         Owner/lsps; remove it to add it from Owner/lsps, and reinstall its plugins"
    );
}

#[test]
fn sets_a_marketplace_the_store_lacks_once_the_listing_shows_it_added() {
    let sandbox = fixture();
    empty_store(&sandbox);
    sandbox.answer_when(CLAUDE, &LIST, LISTED);

    let output = run(&sandbox, "set", PRESENT);

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn fails_a_set_whose_change_the_listing_does_not_show() {
    let sandbox = fixture();
    empty_store(&sandbox);

    let output = run(&sandbox, "set", PRESENT);

    assert_eq!(
        last_error(&output),
        "dsc-claude-marketplace: Claude doesn't list the lsps marketplace after adding it; \
         check that its manifest names it so"
    );
}

#[test]
fn fails_a_removal_the_listing_still_shows() {
    let sandbox = fixture();
    store(&sandbox, "Owner/lsps");
    sandbox.answer_when(CLAUDE, &LIST, LISTED);

    let output = run(&sandbox, "set", r#"{"name": "lsps", "_exist": false}"#);

    assert_eq!(
        last_error(&output),
        "dsc-claude-marketplace: Claude still lists the lsps marketplace after removing it \
         from user settings; another scope may declare it"
    );
}

#[test]
fn refuses_a_kept_marketplace_without_a_repo() {
    let sandbox = fixture();

    let output = run(&sandbox, "test", r#"{"name": "lsps"}"#);

    assert_eq!(
        last_error(&output),
        "dsc-claude-marketplace: a marketplace to keep added needs its repo"
    );
}

#[test]
fn reports_a_listing_it_cannot_read() {
    let sandbox = fixture();
    sandbox.answer_when(CLAUDE, &LIST, "[");

    let output = run(&sandbox, "get", PRESENT);

    let last = last_error(&output);
    assert!(
        last.starts_with("dsc-claude-marketplace: couldn't read Claude's marketplaces: "),
        "{last}"
    );
}

#[test]
fn reports_claude_failing() {
    let sandbox = Sandbox::new();
    let _ = sandbox.failing_stub(CLAUDE, 1);

    let output = run(&sandbox, "get", PRESENT);

    assert_eq!(
        last_error(&output),
        "dsc-claude-marketplace: claude plugin marketplace list --json failed: "
    );
}

#[test]
fn prints_its_manifest() {
    let sandbox = Sandbox::new();
    let output =
        sandbox.output(Command::new(env!("CARGO_BIN_EXE_dsc-claude-marketplace")).arg("manifest"));
    let manifest: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("the manifest as JSON");
    // The crate's version is redacted so a release doesn't rewrite the snapshot.
    insta::assert_json_snapshot!(manifest, {".version" => "[version]"});
}
