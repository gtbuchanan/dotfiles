//! Runs the built `dsc-app-alias` with `LOCALAPPDATA` in a sandbox: what the
//! binary wires together, while the library's tests drive each decision
//! through a path held in memory. No test can install a real alias, which
//! only an app's package does.

use gtbuchanan_test_utils::Sandbox;
use std::process::{Command, Output};

/// Runs `operation` on `instance`, with `LOCALAPPDATA` at the sandbox's
/// root, or unset when `local_app_data` is false.
fn run(sandbox: &Sandbox, operation: &str, instance: &str, local_app_data: bool) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dsc-app-alias"));
    command.args([operation, "--input", instance]);
    if local_app_data {
        command.env("LOCALAPPDATA", sandbox.root());
    } else {
        command.env_remove("LOCALAPPDATA");
    }
    sandbox.output(&mut command)
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn reports_no_local_app_data() {
    let sandbox = Sandbox::new();

    let output = run(&sandbox, "get", r#"{"name":"wt.exe"}"#, false);

    let stderr = stderr(&output);
    assert_eq!(
        stderr.lines().last(),
        Some("dsc-app-alias: LOCALAPPDATA isn't set"),
        "{stderr}"
    );
}

#[test]
fn refuses_a_name_that_reaches_another_folder() {
    let sandbox = Sandbox::new();

    let output = run(&sandbox, "get", r#"{"name":"../wt.exe"}"#, true);

    let stderr = stderr(&output);
    assert_eq!(
        stderr.lines().last(),
        Some("dsc-app-alias: ../wt.exe isn't an alias's file name"),
        "{stderr}"
    );
}

#[cfg(not(windows))]
#[test]
fn reports_no_aliases_off_windows() {
    let sandbox = Sandbox::new();

    let output = run(&sandbox, "get", r#"{"name":"wt.exe"}"#, true);

    let stderr = stderr(&output);
    let path = sandbox
        .root()
        .join("Microsoft")
        .join("WindowsApps")
        .join("wt.exe");
    assert_eq!(
        stderr.lines().last(),
        Some(
            format!(
                "dsc-app-alias: can't read {}: dsc-app-alias manages Windows app execution aliases only",
                path.display()
            )
            .as_str()
        ),
        "{stderr}"
    );
}

#[cfg(windows)]
mod windows {
    use super::{run, stderr};
    use gtbuchanan_test_utils::Sandbox;

    const PATH: &str = r"Microsoft\WindowsApps\wt.exe";

    #[test]
    fn gets_a_missing_alias_as_not_existing() {
        let sandbox = Sandbox::new();

        let output = run(&sandbox, "get", r#"{"name":"wt.exe"}"#, true);

        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains(r#""_exist":false"#), "{stdout}");
    }

    #[test]
    fn leaves_a_real_file_at_the_alias_path() {
        let sandbox = Sandbox::new();
        let path = sandbox.root().join(PATH);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("a directory");
        std::fs::write(&path, b"").expect("a file");

        let _ = run(&sandbox, "set", r#"{"name":"wt.exe","_exist":false}"#, true);

        assert!(sandbox.exists(PATH));
    }

    #[test]
    fn refuses_to_create_a_missing_alias() {
        let sandbox = Sandbox::new();

        let output = run(&sandbox, "set", r#"{"name":"wt.exe"}"#, true);

        let stderr = stderr(&output);
        assert_eq!(
            stderr.lines().last(),
            Some(
                "dsc-app-alias: can't create an app execution alias: the app that owns it installs it"
            ),
            "{stderr}"
        );
    }
}

#[test]
fn prints_its_manifest() {
    let sandbox = Sandbox::new();
    let output = sandbox.output(Command::new(env!("CARGO_BIN_EXE_dsc-app-alias")).arg("manifest"));
    let manifest: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("the manifest as JSON");
    // The crate's version is redacted so a release doesn't rewrite the snapshot.
    insta::assert_json_snapshot!(manifest, {".version" => "[version]"});
}
