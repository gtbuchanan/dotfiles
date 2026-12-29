//! Runs the built `dsc-font` on each OS's path: what the binary wires
//! together, while the library's tests drive each decision through a fake
//! platform. On Termux its home is a sandbox and `termux-reload-settings` a
//! stub; on Windows no test writes, since that would change the registry
//! of whatever machine runs the suite.

use gtbuchanan_test_utils::Sandbox;
use std::process::{Command, Output};

/// An instance making the fonts in the sandbox's `fonts` available, with
/// `extra` properties.
fn instance(sandbox: &Sandbox, extra: &serde_json::Value) -> String {
    let mut instance = serde_json::json!({"path": sandbox.root().join("fonts")});
    if let (Some(instance), Some(extra)) = (instance.as_object_mut(), extra.as_object()) {
        instance.extend(extra.clone());
    }
    instance.to_string()
}

/// Runs the binary with `sandbox` as its home and its `bin` first on PATH.
fn run(sandbox: &Sandbox, operation: &str, instance: &str) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dsc-font"));
    command
        .args([operation, "--input", instance])
        .env("HOME", sandbox.root())
        .env("PATH", sandbox.path_with("bin"));
    sandbox.output(&mut command)
}

#[cfg(target_os = "android")]
mod termux {
    use super::{Sandbox, instance, run};
    use std::fs;

    /// A sandbox whose `fonts` holds `Mono.ttf`, with a stub reload.
    fn fonts() -> Sandbox {
        let sandbox = Sandbox::new();
        let dir = sandbox.root().join("fonts");
        fs::create_dir_all(&dir).expect("the font directory");
        fs::write(dir.join("Mono.ttf"), "font").expect("the font");
        let _ = sandbox.answering_stub("bin/termux-reload-settings", "");
        sandbox
    }

    #[test]
    fn links_termux_s_font_file_under_home() {
        let sandbox = fonts();

        let _ = run(
            &sandbox,
            "set",
            &instance(&sandbox, &serde_json::json!({"termuxFont": "Mono.ttf"})),
        );

        assert_eq!(
            fs::read_link(sandbox.root().join(".termux/font.ttf")).ok(),
            Some(sandbox.root().join("fonts/Mono.ttf"))
        );
    }

    #[test]
    fn has_termux_reload_the_font() {
        let sandbox = fonts();

        let _ = run(
            &sandbox,
            "set",
            &instance(&sandbox, &serde_json::json!({"termuxFont": "Mono.ttf"})),
        );

        assert_eq!(sandbox.runs("bin/termux-reload-settings"), 1);
    }

    #[test]
    fn refuses_a_font_name_that_is_a_path() {
        let sandbox = fonts();

        let output = run(
            &sandbox,
            "get",
            &instance(&sandbox, &serde_json::json!({"termuxFont": "../Mono.ttf"})),
        );

        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(
            stderr.lines().last(),
            Some(r#"dsc-font: termuxFont "../Mono.ttf" isn't a file name"#),
            "{stderr}"
        );
    }

    #[test]
    fn refuses_a_font_missing_from_the_directory() {
        let sandbox = fonts();

        let output = run(
            &sandbox,
            "set",
            &instance(&sandbox, &serde_json::json!({"termuxFont": "Sans.ttf"})),
        );

        let stderr = String::from_utf8_lossy(&output.stderr);
        let line = format!(
            "dsc-font: {} has no font Sans.ttf",
            sandbox.root().join("fonts").display()
        );
        assert_eq!(stderr.lines().last(), Some(line.as_str()), "{stderr}");
    }
}

#[cfg(not(any(windows, target_os = "android")))]
mod elsewhere {
    use super::{Sandbox, instance, run};

    #[test]
    fn tests_a_font_directory_as_in_state() {
        let sandbox = Sandbox::new();

        let output = run(
            &sandbox,
            "test",
            &instance(&sandbox, &serde_json::json!({})),
        );

        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains(r#""_inDesiredState":true"#), "{stdout}");
    }

    #[test]
    fn refuses_a_termux_font() {
        let sandbox = Sandbox::new();

        let output = run(
            &sandbox,
            "get",
            &instance(&sandbox, &serde_json::json!({"termuxFont": "Mono.ttf"})),
        );

        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(
            stderr.lines().last(),
            Some("dsc-font: termuxFont applies on Termux only"),
            "{stderr}"
        );
    }
}

#[cfg(windows)]
mod windows {
    use super::{Sandbox, instance, run};

    #[test]
    fn gets_an_empty_font_directory_as_registered() {
        let sandbox = Sandbox::new();

        let output = run(&sandbox, "get", &instance(&sandbox, &serde_json::json!({})));

        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains(r#""registered":true"#), "{stdout}");
    }
}

#[test]
fn prints_its_manifest() {
    let sandbox = Sandbox::new();
    let output = sandbox.output(Command::new(env!("CARGO_BIN_EXE_dsc-font")).arg("manifest"));
    let manifest: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("the manifest as JSON");
    // The crate's version is redacted so a release doesn't rewrite the snapshot.
    insta::assert_json_snapshot!(manifest, {".version" => "[version]"});
}
