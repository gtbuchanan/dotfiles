//! Runs the built `dsc-claude-plugin` against a plugin store in a sandbox
//! `CLAUDE_CONFIG_DIR`, with a native stub for `claude` on PATH that counts
//! its runs. Starting the real `claude` is what the store saves, so each test
//! states whether the resource may start it.

use gtbuchanan_test_utils::Sandbox;
use std::process::{Command, Output};

const CLAUDE: &str = "bin/claude";
const PLUGIN: &str = "vtsls@lsps";
const LIST: [&str; 3] = ["plugin", "list", "--json"];
const LISTED: &str = r#"[{"id": "vtsls@lsps", "scope": "user", "enabled": true}]"#;

/// A sandbox whose `claude` lists nothing installed unless a test says
/// otherwise.
fn fixture() -> Sandbox {
    let sandbox = Sandbox::new();
    let _ = sandbox.answering_stub(CLAUDE, "[]");
    sandbox
}

/// Records `plugin` in the sandbox's store as installed at `scope`.
fn store(sandbox: &Sandbox, scope: &str) {
    let dir = sandbox.root().join("config/plugins");
    std::fs::create_dir_all(&dir).unwrap();
    let contents = format!(
        r#"{{"version": 2, "plugins": {{"{PLUGIN}": [{{"scope": "{scope}", "installPath": "/c"}}]}}}}"#
    );
    std::fs::write(dir.join("installed_plugins.json"), contents).unwrap();
}

/// Runs the resource's `operation` on `instance`.
fn run(sandbox: &Sandbox, operation: &str, instance: &str) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dsc-claude-plugin"));
    command
        .args([operation, "--input", instance])
        .env("CLAUDE_CONFIG_DIR", sandbox.root().join("config"))
        .env("PATH", sandbox.path_with("bin"));
    sandbox.output(&mut command)
}

fn installed() -> String {
    format!(r#"{{"plugin": "{PLUGIN}"}}"#)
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
fn tests_a_plugin_from_the_store_without_starting_claude() {
    let sandbox = fixture();
    store(&sandbox, "user");

    let _ = run(&sandbox, "test", &installed());

    assert_eq!(sandbox.runs(CLAUDE), 0);
}

#[test]
fn reports_a_plugin_the_store_records_at_user_scope_as_in_its_desired_state() {
    let sandbox = fixture();
    store(&sandbox, "user");

    let output = run(&sandbox, "test", &installed());

    assert!(stdout(&output).contains(r#""_inDesiredState":true"#));
}

#[test]
fn asks_claude_where_the_store_is_missing() {
    let sandbox = fixture();
    sandbox.answer_when(CLAUDE, &LIST, LISTED);

    let output = run(&sandbox, "test", &installed());

    assert!(stdout(&output).contains(r#""_inDesiredState":true"#));
}

#[test]
fn sets_a_plugin_the_store_holds_as_declared_without_starting_claude() {
    let sandbox = fixture();
    store(&sandbox, "user");

    let _ = run(&sandbox, "set", &installed());

    assert_eq!(sandbox.runs(CLAUDE), 0);
}

#[test]
fn sets_a_plugin_the_store_lacks_once_the_listing_shows_it_installed() {
    let sandbox = fixture();
    store(&sandbox, "project");
    sandbox.answer_when(CLAUDE, &LIST, LISTED);

    let output = run(&sandbox, "set", &installed());

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn fails_a_set_whose_change_the_listing_does_not_show() {
    let sandbox = fixture();
    store(&sandbox, "project");

    let output = run(&sandbox, "set", &installed());

    assert_eq!(
        last_error(&output),
        "dsc-claude-plugin: Claude doesn't hold vtsls@lsps as declared after installing it"
    );
}

#[test]
fn fails_an_uninstall_the_listing_still_shows() {
    let sandbox = fixture();
    store(&sandbox, "user");
    sandbox.answer_when(CLAUDE, &LIST, LISTED);

    let output = run(
        &sandbox,
        "set",
        &format!(r#"{{"plugin": "{PLUGIN}", "_exist": false}}"#),
    );

    assert_eq!(
        last_error(&output),
        "dsc-claude-plugin: Claude doesn't hold vtsls@lsps as declared after uninstalling it"
    );
}

#[test]
fn reports_a_listing_it_cannot_read() {
    let sandbox = fixture();
    sandbox.answer_when(CLAUDE, &LIST, "[");

    let output = run(&sandbox, "get", &installed());

    let last = last_error(&output);
    assert!(
        last.starts_with("dsc-claude-plugin: couldn't read Claude's plugins: "),
        "{last}"
    );
}

#[test]
fn reports_no_claude_on_path() {
    let sandbox = Sandbox::new();

    let output = sandbox.output(
        Command::new(env!("CARGO_BIN_EXE_dsc-claude-plugin"))
            .args(["get", "--input", &installed()])
            .env("CLAUDE_CONFIG_DIR", sandbox.root().join("config"))
            .env("PATH", sandbox.root().join("bin")),
    );

    let last = last_error(&output);
    assert!(
        last.starts_with("dsc-claude-plugin: couldn't find claude: "),
        "{last}"
    );
}

#[test]
fn prints_its_manifest() {
    let sandbox = Sandbox::new();
    let output =
        sandbox.output(Command::new(env!("CARGO_BIN_EXE_dsc-claude-plugin")).arg("manifest"));
    let manifest: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("the manifest as JSON");
    // The crate's version is redacted so a release doesn't rewrite the snapshot.
    insta::assert_json_snapshot!(manifest, {".version" => "[version]"});
}
