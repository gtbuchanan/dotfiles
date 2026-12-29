//! Runs the built `dsc-file-purge` against a directory in a sandbox: what
//! the binary wires together, while the library's tests drive each decision
//! through a directory held in memory.

use gtbuchanan_test_utils::Sandbox;
use std::fs;
use std::process::{Command, Output};

/// A sandbox whose `desktop` holds `files`, and a subdirectory for each of
/// `dirs`.
fn desktop(files: &[&str], dirs: &[&str]) -> Sandbox {
    let sandbox = Sandbox::new();
    let desktop = sandbox.root().join("desktop");
    fs::create_dir_all(&desktop).expect("a directory");
    for file in files {
        fs::write(desktop.join(file), "").expect("a file");
    }
    for dir in dirs {
        fs::create_dir(desktop.join(dir)).expect("a subdirectory");
    }
    sandbox
}

fn run(sandbox: &Sandbox, operation: &str) -> Output {
    let instance = serde_json::json!({
        "directory": sandbox.root().join("desktop"),
        "extension": "lnk",
    });
    sandbox.output(Command::new(env!("CARGO_BIN_EXE_dsc-file-purge")).args([
        operation,
        "--input",
        &instance.to_string(),
    ]))
}

/// The names `desktop` holds, sorted.
fn left(sandbox: &Sandbox) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(sandbox.root().join("desktop"))
        .expect("the directory")
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    names
}

#[test]
fn gets_the_matching_files() {
    let sandbox = desktop(&["b.lnk", "A.LNK", "desktop.ini"], &[]);

    let output = run(&sandbox, "get");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(r#""files":["A.LNK","b.lnk"]"#), "{stdout}");
}

#[test]
fn deletes_only_the_matching_files() {
    let sandbox = desktop(&["a.lnk", "B.LNK", "desktop.ini"], &["folder.lnk"]);

    let _ = run(&sandbox, "set");

    assert_eq!(left(&sandbox), ["desktop.ini", "folder.lnk"]);
}

#[test]
fn tests_a_missing_directory_as_in_state() {
    let sandbox = Sandbox::new();

    let output = run(&sandbox, "test");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(r#""_inDesiredState":true"#), "{stdout}");
}

/* A read-only directory makes deleting a file in it a permission refusal.
 * Root ignores the mode, so where a probe file can still be written the
 * refusal can't be staged and the test has nothing to check. */
#[cfg(unix)]
#[test]
fn warns_dsc_about_a_file_it_may_not_delete() {
    use std::os::unix::fs::PermissionsExt;

    let sandbox = desktop(&["a.lnk"], &[]);
    let directory = sandbox.root().join("desktop");
    let mode = |mode| fs::set_permissions(&directory, fs::Permissions::from_mode(mode));
    mode(0o555).expect("a read-only directory");
    if fs::write(directory.join("probe"), "").is_ok() {
        mode(0o755).expect("a writable directory");
        return;
    }

    let output = run(&sandbox, "set");
    mode(0o755).expect("a writable directory");

    let stderr = String::from_utf8_lossy(&output.stderr);
    let first: serde_json::Value = serde_json::from_str(stderr.lines().next().unwrap_or_default())
        .unwrap_or_else(|error| panic!("{error}: {stderr}"));
    assert_eq!(
        first,
        serde_json::json!({
            "warn": format!("dsc-file-purge: not allowed to delete {}", directory.join("a.lnk").display())
        })
    );
}

#[test]
fn prints_its_manifest() {
    let sandbox = Sandbox::new();
    let output = sandbox.output(Command::new(env!("CARGO_BIN_EXE_dsc-file-purge")).arg("manifest"));
    let manifest: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("the manifest as JSON");
    // The crate's version is redacted so a release doesn't rewrite the snapshot.
    insta::assert_json_snapshot!(manifest, {".version" => "[version]"});
}
