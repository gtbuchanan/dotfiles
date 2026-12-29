//! Runs the built `dsc-shortcut` against links in a sandbox: what the binary
//! wires together, while the library's tests drive each decision through a
//! link held in memory.

use gtbuchanan_test_utils::Sandbox;
use std::process::{Command, Output};

/// Runs `operation` on `instance`, which `serde_json` writes.
fn run(sandbox: &Sandbox, operation: &str, instance: &serde_json::Value) -> Output {
    sandbox.output(Command::new(env!("CARGO_BIN_EXE_dsc-shortcut")).args([
        operation,
        "--input",
        &instance.to_string(),
    ]))
}

#[cfg(not(windows))]
#[test]
fn reports_no_shortcuts_off_windows() {
    let sandbox = Sandbox::new();
    let instance = serde_json::json!({
        "path": sandbox.root().join("Ping.lnk"),
        "target": "/bin/ping",
    });

    let output = run(&sandbox, "get", &instance);

    let stderr = String::from_utf8_lossy(&output.stderr);
    let line = format!(
        "dsc-shortcut: can't read {}: dsc-shortcut manages Windows shortcuts only",
        sandbox.root().join("Ping.lnk").display()
    );
    assert_eq!(stderr.lines().last(), Some(line.as_str()), "{stderr}");
}

#[cfg(windows)]
mod windows {
    use super::run;
    use gtbuchanan_test_utils::Sandbox;
    use serde_json::{Value, json};

    /// A link in a directory that doesn't exist yet, to a target that does,
    /// since the shell resolves a link's target when it saves.
    fn ping(sandbox: &Sandbox, exist: bool) -> Value {
        let system = std::env::var("SystemRoot").expect("SystemRoot");
        json!({
            "path": sandbox.root().join(r"Links\Ping.lnk"),
            "target": format!(r"{system}\System32\PING.EXE"),
            "_exist": exist,
        })
    }

    fn stdout(output: &std::process::Output) -> String {
        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    #[test]
    fn writes_a_link_its_directory_lacks() {
        let sandbox = Sandbox::new();

        let _ = run(&sandbox, "set", &ping(&sandbox, true));

        assert!(sandbox.exists(r"Links\Ping.lnk"));
    }

    #[test]
    fn tests_a_link_it_wrote_as_in_state() {
        let sandbox = Sandbox::new();
        let _ = run(&sandbox, "set", &ping(&sandbox, true));

        let output = run(&sandbox, "test", &ping(&sandbox, true));

        assert!(
            stdout(&output).contains(r#""_inDesiredState":true"#),
            "{}",
            stdout(&output)
        );
    }

    #[test]
    fn removes_a_link_none_is_wanted_at() {
        let sandbox = Sandbox::new();
        let _ = run(&sandbox, "set", &ping(&sandbox, true));

        let _ = run(&sandbox, "set", &ping(&sandbox, false));

        assert!(!sandbox.exists(r"Links\Ping.lnk"));
    }
}

#[test]
fn prints_its_manifest() {
    let sandbox = Sandbox::new();
    let output = sandbox.output(Command::new(env!("CARGO_BIN_EXE_dsc-shortcut")).arg("manifest"));
    let manifest: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("the manifest as JSON");
    // The crate's version is redacted so a release doesn't rewrite the snapshot.
    insta::assert_json_snapshot!(manifest, {".version" => "[version]"});
}
