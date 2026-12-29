//! Runs the built `dsc-mise-install` with a stub for `mise` on PATH and the
//! sandbox as home. A native stub answers each call by its exact arguments,
//! which also checks that every call runs from home. It keeps no state, so
//! the one case that needs mise to change its answer after an install uses an
//! sh stub, on Unix alone.

use gtbuchanan_test_utils::Sandbox;
use std::process::{Command, Output};

const MISE: &str = "bin/mise";

/// What `mise ls --missing --json` prints when ripgrep's pin isn't installed.
const RIPGREP_MISSING: &str = r#"{"ripgrep": [{"version": "16.0.0", "installed": false}]}"#;

/// `args` after `-C <home>`, as the resource passes them.
fn from_home<'a>(sandbox: &'a Sandbox, args: &[&'a str]) -> Vec<&'a str> {
    let home = sandbox.root().to_str().expect("a UTF-8 sandbox path");
    [&["-C", home], args].concat()
}

/// A sandbox whose `mise` exits 0 and lists nothing missing for any
/// arguments, as on a host with every pin installed.
fn fixture() -> Sandbox {
    let sandbox = Sandbox::new();
    let _ = sandbox.answering_stub(MISE, "{}");
    sandbox
}

/// A sandbox whose `mise` reports ripgrep's pin missing, and whose install
/// leaves it so.
fn ripgrep_missing() -> Sandbox {
    let sandbox = fixture();
    sandbox.answer_when(
        MISE,
        &from_home(&sandbox, &["ls", "--missing", "--json"]),
        RIPGREP_MISSING,
    );
    sandbox
}

fn run(sandbox: &Sandbox, operation: &str) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dsc-mise-install"));
    command
        .args([operation, "--input", "{}"])
        .env("PATH", sandbox.path_with("bin"))
        .env("HOME", sandbox.root())
        .env("USERPROFILE", sandbox.root());
    sandbox.output(&mut command)
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn reports_a_host_with_every_pin_installed_in_its_desired_state() {
    let sandbox = fixture();

    let output = run(&sandbox, "test");

    assert!(
        stdout(&output).contains(r#""_inDesiredState":true"#),
        "{}",
        stdout(&output)
    );
}

#[test]
fn reports_no_tools_missing_on_a_host_with_every_pin_installed() {
    let sandbox = fixture();

    let output = run(&sandbox, "get");

    assert!(
        stdout(&output).contains(r#""missing":[]"#),
        "{}",
        stdout(&output)
    );
}

#[test]
fn reports_a_missing_pin_out_of_its_desired_state() {
    let sandbox = ripgrep_missing();

    let output = run(&sandbox, "test");

    assert!(
        stdout(&output).contains(r#""_inDesiredState":false"#),
        "{}",
        stdout(&output)
    );
}

#[test]
fn names_a_missing_pin() {
    let sandbox = ripgrep_missing();

    let output = run(&sandbox, "get");

    assert!(
        stdout(&output).contains(r#""missing":["ripgrep@16.0.0"]"#),
        "{}",
        stdout(&output)
    );
}

/* `set` runs on every apply, so a host already in state must start no
 * install: mise runs once, for the listing. */
#[test]
fn sets_a_host_with_every_pin_installed_without_installing() {
    let sandbox = fixture();

    let output = run(&sandbox, "set");

    assert!(output.status.success());
    assert_eq!(sandbox.runs(MISE), 1);
}

#[test]
fn fails_a_set_whose_install_leaves_a_pin_missing() {
    let sandbox = ripgrep_missing();

    let output = run(&sandbox, "set");

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        stderr.lines().last(),
        Some("dsc-mise-install: mise install left ripgrep@16.0.0 missing"),
        "{stderr}"
    );
}

#[test]
fn fails_a_set_whose_install_fails() {
    let sandbox = ripgrep_missing();
    sandbox.fail_when(MISE, &from_home(&sandbox, &["install"]), 1);

    let output = run(&sandbox, "set");

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        stderr.lines().last(),
        Some("dsc-mise-install: mise install failed: "),
        "{stderr}"
    );
}

/* A listing that fails, such as on a config mise can't read, is an error
 * rather than a state. */
#[test]
fn fails_a_test_whose_listing_fails() {
    let sandbox = fixture();
    sandbox.fail_when(
        MISE,
        &from_home(&sandbox, &["ls", "--missing", "--json"]),
        1,
    );

    let output = run(&sandbox, "test");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        stderr.lines().last(),
        Some("dsc-mise-install: mise ls failed: "),
        "{stderr}"
    );
}

#[cfg(unix)]
#[test]
fn sets_a_missing_pin_installed() {
    let sandbox = Sandbox::new();
    let marker = sandbox.root().join("installed");
    sandbox.stub(
        MISE,
        &format!(
            r#"case "$*" in
  *' ls --missing --json')
    if [ -e '{marker}' ]; then echo '{{}}'; else echo '{RIPGREP_MISSING}'; fi ;;
  *' install') touch '{marker}' ;;
esac"#,
            marker = marker.display()
        ),
    );

    let output = run(&sandbox, "set");

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        stdout(&output).contains(r#""missing":[]"#),
        "{}",
        stdout(&output)
    );
}

#[test]
fn reports_the_install_to_dsc_as_progress() {
    let sandbox = ripgrep_missing();

    let output = run(&sandbox, "set");

    let stderr = String::from_utf8_lossy(&output.stderr);
    let first: serde_json::Value = serde_json::from_str(stderr.lines().next().unwrap_or_default())
        .unwrap_or_else(|error| panic!("{error}: {stderr}"));
    assert_eq!(
        first,
        serde_json::json!({ "info": "dsc-mise-install: installing ripgrep@16.0.0" })
    );
}

#[test]
fn prints_its_manifest() {
    let sandbox = Sandbox::new();
    let output =
        sandbox.output(Command::new(env!("CARGO_BIN_EXE_dsc-mise-install")).arg("manifest"));
    let manifest: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("the manifest as JSON");
    // The crate's version is redacted so a release doesn't rewrite the snapshot.
    insta::assert_json_snapshot!(manifest, {".version" => "[version]"});
}
