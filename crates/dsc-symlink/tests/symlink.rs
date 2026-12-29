//! Runs the built `dsc-symlink` against links in a sandbox: what the binary
//! wires together, while the library's tests drive each decision through a
//! path held in memory.

use dotfiles_dsc_symlink::{Found, link};
use gtbuchanan_test_utils::Sandbox;
use std::fs;
use std::process::{Command, Output};

/// A sandbox holding the file `target`, for a link to point at.
fn with_target() -> Sandbox {
    let sandbox = Sandbox::new();
    fs::write(sandbox.root().join("target"), "").expect("the target");
    sandbox
}

/// Runs `operation` on a link at `links/agent` to the sandbox's `target`,
/// kept or removed by `exist`.
fn run(sandbox: &Sandbox, operation: &str, exist: bool) -> Output {
    let instance = serde_json::json!({
        "path": sandbox.root().join("links").join("agent"),
        "target": sandbox.root().join("target"),
        "_exist": exist,
    });
    sandbox.output(Command::new(env!("CARGO_BIN_EXE_dsc-symlink")).args([
        operation,
        "--input",
        &instance.to_string(),
    ]))
}

fn found(sandbox: &Sandbox) -> Found {
    link::find(&sandbox.root().join("links").join("agent")).expect("the path inspected")
}

#[test]
fn creates_a_link_its_directory_lacks() {
    let sandbox = with_target();

    let _ = run(&sandbox, "set", true);

    assert_eq!(
        found(&sandbox),
        Found::Symlink(sandbox.root().join("target"))
    );
}

#[test]
fn tests_a_link_it_created_as_in_state() {
    let sandbox = with_target();
    let _ = run(&sandbox, "set", true);

    let output = run(&sandbox, "test", true);

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(r#""_inDesiredState":true"#), "{stdout}");
}

#[test]
fn removes_a_link_none_is_wanted_at() {
    let sandbox = with_target();
    let _ = run(&sandbox, "set", true);

    let _ = run(&sandbox, "set", false);

    assert_eq!(found(&sandbox), Found::Missing);
}

#[test]
fn leaves_a_file_that_is_no_link() {
    let sandbox = with_target();
    fs::create_dir(sandbox.root().join("links")).expect("a directory");
    fs::write(sandbox.root().join("links").join("agent"), "mine").expect("a file");

    let _ = run(&sandbox, "set", false);

    assert_eq!(found(&sandbox), Found::Other);
}

#[test]
fn refuses_to_replace_a_directory() {
    let sandbox = with_target();
    let path = sandbox.root().join("links").join("agent");
    fs::create_dir_all(&path).expect("a directory");

    let output = run(&sandbox, "set", true);

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        stderr.lines().last(),
        Some(
            format!(
                "dsc-symlink: won't replace the directory {}",
                path.display()
            )
            .as_str()
        ),
        "{stderr}"
    );
}

#[test]
fn prints_its_manifest() {
    let sandbox = Sandbox::new();
    let output = sandbox.output(Command::new(env!("CARGO_BIN_EXE_dsc-symlink")).arg("manifest"));
    let manifest: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("the manifest as JSON");
    // The crate's version is redacted so a release doesn't rewrite the snapshot.
    insta::assert_json_snapshot!(manifest, {".version" => "[version]"});
}
