//! Runs the built `dsc-ps-module` on operations that never reach the feed,
//! with `HOME` in a sandbox: what the binary wires together, while the
//! library's tests drive each decision through a fake feed and pwsh.

/* Windows puts the module root under the Documents known folder, which a test
 * can't point at a sandbox. */
#![cfg(not(windows))]

use dotfiles_test_utils::Sandbox;
use std::fs;
use std::process::{Command, Output};

/// An instance keeping `tool` 1.0.0 installed from the Gallery.
const INSTANCE: &str = r#"{"modules":[{"name":"tool","version":"1.0.0"}]}"#;

/// A sandbox whose module root records `tool` 1.0.0 from the Gallery.
fn installed() -> Sandbox {
    let sandbox = Sandbox::new();
    let module = sandbox
        .root()
        .join(".local/share/powershell/Modules/tool/1.0.0");
    fs::create_dir_all(&module).expect("the module directory");
    fs::write(
        module.join("PSGetModuleInfo.xml"),
        r#"<Objs><Obj><MS><S N="Repository">PSGallery</S></MS></Obj></Objs>"#,
    )
    .expect("the record");
    sandbox
}

fn run(sandbox: &Sandbox, operation: &str) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dsc-ps-module"));
    command
        .args([operation, "--input", INSTANCE])
        .env("HOME", sandbox.root());
    sandbox.output(&mut command)
}

#[test]
fn tests_a_module_recorded_from_its_repository_as_in_state() {
    let sandbox = installed();

    let output = run(&sandbox, "test");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(r#""_inDesiredState":true"#), "{stdout}");
}

#[test]
fn gets_a_module_without_a_record_as_missing() {
    let sandbox = Sandbox::new();

    let output = run(&sandbox, "get");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains(r#""missing":[{"name":"tool","version":"1.0.0"}]"#),
        "{stdout}"
    );
}
