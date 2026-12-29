//! Runs the built `dsc-vs-components` with `ProgramFiles(x86)` pointing at a
//! sandbox that holds native stubs for `vswhere` and `setup`. A stub answers
//! the same on every run, so a `set` that changes components never sees the
//! change: the tests check what it ran, and the library's tests cover what
//! the installer's exit codes mean.

use gtbuchanan_test_utils::Sandbox;
use std::process::{Command, Output};

const VSWHERE: &str = "Microsoft Visual Studio/Installer/vswhere";
const SETUP: &str = "Microsoft Visual Studio/Installer/setup";

/// vswhere's report of one Community installation holding the C++ tools.
const COMMUNITY: &str = r#"[{
    "installationPath": "C:\\VS\\Community",
    "channelId": "VisualStudio.18.Release",
    "productId": "Microsoft.VisualStudio.Product.Community",
    "packages": [{"id": "Microsoft.VisualStudio.Component.VC.Tools.x86.x64"}]
}]"#;

/// An instance on the installation `COMMUNITY` describes.
fn instance(components: &str, exist: bool) -> String {
    format!(
        r#"{{"productId": "Microsoft.VisualStudio.Product.Community", "channelId": "VisualStudio.18.Release", "components": [{components}], "_exist": {exist}}}"#
    )
}

/// A sandbox whose `vswhere` reports `report` and whose `setup` succeeds.
fn fixture(report: &str) -> Sandbox {
    let sandbox = Sandbox::new();
    let _ = sandbox.answering_stub(VSWHERE, report);
    let _ = sandbox.answering_stub(SETUP, "");
    sandbox
}

fn run(sandbox: &Sandbox, operation: &str, instance: &str) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dsc-vs-components"));
    command
        .args([operation, "--input", instance])
        .env("ProgramFiles(x86)", sandbox.root());
    sandbox.output(&mut command)
}

#[test]
fn reports_components_vswhere_lists_as_in_their_desired_state() {
    let sandbox = fixture(COMMUNITY);

    let output = run(
        &sandbox,
        "test",
        &instance(
            r#""Microsoft.VisualStudio.Component.VC.Tools.x86.x64""#,
            true,
        ),
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(r#""_inDesiredState":true"#), "{stdout}");
}

#[test]
fn reports_a_component_vswhere_omits_as_missing() {
    let sandbox = fixture(COMMUNITY);

    let output = run(
        &sandbox,
        "get",
        &instance(r#""Microsoft.VisualStudio.Component.ClassDesigner""#, true),
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains(r#""missing":["Microsoft.VisualStudio.Component.ClassDesigner"]"#),
        "{stdout}"
    );
}

/* The installer takes minutes even with nothing to do, so a list already
 * held must not start it. */
#[test]
fn sets_components_already_installed_without_running_the_installer() {
    let sandbox = fixture(COMMUNITY);

    let _ = run(
        &sandbox,
        "set",
        &instance(
            r#""Microsoft.VisualStudio.Component.VC.Tools.x86.x64""#,
            true,
        ),
    );

    assert_eq!(sandbox.runs(SETUP), 0);
}

#[test]
fn adds_a_missing_component_to_the_installation_vswhere_reports() {
    let sandbox = fixture(COMMUNITY);

    let _ = run(
        &sandbox,
        "set",
        &instance(r#""Microsoft.VisualStudio.Component.ClassDesigner""#, true),
    );

    assert_eq!(
        sandbox.recorded_args(SETUP),
        Some(
            [
                "modify",
                "--installPath",
                "C:\\VS\\Community",
                "--add",
                "Microsoft.VisualStudio.Component.ClassDesigner",
                "--quiet",
                "--norestart",
            ]
            .map(str::to_owned)
            .to_vec()
        )
    );
}

#[test]
fn fails_a_set_the_installer_leaves_unsettled() {
    let sandbox = fixture(COMMUNITY);

    let output = run(
        &sandbox,
        "set",
        &instance(r#""Microsoft.VisualStudio.Component.ClassDesigner""#, true),
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        stderr.lines().last(),
        Some(
            "dsc-vs-components: the Visual Studio installer left Microsoft.VisualStudio.Component.ClassDesigner uninstalled"
        ),
        "{stderr}"
    );
}

#[test]
fn fails_when_the_installer_fails() {
    let sandbox = fixture(COMMUNITY);
    let _ = sandbox.failing_stub(SETUP, 1);

    let output = run(
        &sandbox,
        "set",
        &instance(r#""Microsoft.VisualStudio.Component.ClassDesigner""#, true),
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        stderr.lines().last(),
        Some(
            "dsc-vs-components: the Visual Studio installer failed with exit code 1 (its logs are the dd_*.log files in %TEMP%)"
        ),
        "{stderr}"
    );
}

#[test]
fn fails_when_vswhere_fails() {
    let sandbox = fixture(COMMUNITY);
    let _ = sandbox.failing_stub(VSWHERE, 1);

    let output = run(
        &sandbox,
        "test",
        &instance(r#""Microsoft.VisualStudio.Component.ClassDesigner""#, true),
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        stderr.lines().last(),
        Some("dsc-vs-components: vswhere failed: "),
        "{stderr}"
    );
}

/* Without -all, vswhere leaves out an installation an interrupted run left
 * incomplete, which would read as no installation at all. */
#[test]
fn asks_vswhere_for_incomplete_installations_too() {
    let sandbox = fixture(COMMUNITY);

    let _ = run(
        &sandbox,
        "test",
        &instance(r#""Microsoft.VisualStudio.Component.ClassDesigner""#, true),
    );

    let args = sandbox.recorded_args(VSWHERE).unwrap_or_default();
    assert!(args.iter().any(|arg| arg == "-all"), "{args:?}");
}

#[test]
fn names_the_product_and_channel_when_no_installation_matches() {
    let sandbox = fixture("[]");

    let output = run(
        &sandbox,
        "test",
        &instance(r#""Microsoft.VisualStudio.Component.ClassDesigner""#, true),
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        stderr.trim(),
        "dsc-vs-components: Microsoft.VisualStudio.Product.Community isn't installed from VisualStudio.18.Release"
    );
}

#[test]
fn reports_absent_components_without_an_installation_as_in_their_desired_state() {
    let sandbox = fixture("[]");

    let output = run(
        &sandbox,
        "test",
        &instance(r#""Microsoft.VisualStudio.Component.ClassDesigner""#, false),
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(r#""_inDesiredState":true"#), "{stdout}");
}

#[test]
fn fails_without_program_files_x86() {
    let sandbox = fixture(COMMUNITY);
    let mut command = Command::new(env!("CARGO_BIN_EXE_dsc-vs-components"));
    command
        .args(["test", "--input", &instance(r#""A.B""#, true)])
        .env_remove("ProgramFiles(x86)");

    let output = sandbox.output(&mut command);

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        stderr.lines().last(),
        Some("dsc-vs-components: ProgramFiles(x86) isn't set"),
        "{stderr}"
    );
}

#[test]
fn reports_an_install_to_dsc_as_progress() {
    let sandbox = fixture(COMMUNITY);

    let output = run(
        &sandbox,
        "set",
        &instance(r#""Microsoft.VisualStudio.Component.ClassDesigner""#, true),
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    let first: serde_json::Value = serde_json::from_str(stderr.lines().next().unwrap_or_default())
        .unwrap_or_else(|error| panic!("{error}: {stderr}"));
    assert_eq!(
        first,
        serde_json::json!({
            "info": "dsc-vs-components: installing Microsoft.VisualStudio.Component.ClassDesigner"
        })
    );
}

#[test]
fn fails_without_vswhere_to_run() {
    let sandbox = Sandbox::new();

    let output = run(&sandbox, "test", &instance(r#""A.B""#, true));

    let stderr = String::from_utf8_lossy(&output.stderr);
    let last = stderr.lines().last().unwrap_or_default();
    assert!(
        last.starts_with("dsc-vs-components: couldn't run vswhere: "),
        "{stderr}"
    );
}

#[test]
fn fails_on_vswhere_output_that_is_not_json() {
    let sandbox = fixture("not json");

    let output = run(&sandbox, "test", &instance(r#""A.B""#, true));

    let stderr = String::from_utf8_lossy(&output.stderr);
    let last = stderr.lines().last().unwrap_or_default();
    assert!(
        last.starts_with("dsc-vs-components: couldn't read vswhere's output: "),
        "{stderr}"
    );
}

#[test]
fn prints_its_manifest() {
    let sandbox = Sandbox::new();
    let output =
        sandbox.output(Command::new(env!("CARGO_BIN_EXE_dsc-vs-components")).arg("manifest"));
    let manifest: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("the manifest as JSON");
    // The crate's version is redacted so a release doesn't rewrite the snapshot.
    insta::assert_json_snapshot!(manifest, {".version" => "[version]"});
}
