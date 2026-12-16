//! The built `dsc-apply` against a stubbed `dsc`: what it hands `dsc`, what
//! it reports, and how it exits. The decisions behind them are covered by the
//! unit tests.

use dotfiles_test_utils::Sandbox;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// `dsc config set` output in which `keys` changed and `acl` didn't.
const RESULTS: &str = r#"{"results":[
    {"name":"keys","type":"Microsoft.Filesystem.File/Content","result":{"changedProperties":["content"]}},
    {"name":"acl","type":"Microsoft.Windows.Filesystem/AccessControlList","result":{"changedProperties":null}}
]}"#;

fn document(sandbox: &Sandbox) -> PathBuf {
    sandbox.root().join("admin.dsc.yaml")
}

/// `dsc-apply` run on the sandbox's document with `dsc`, plus `extra`.
fn run(sandbox: &Sandbox, dsc: &Path, extra: &[&str]) -> Output {
    sandbox.output(
        Command::new(env!("CARGO_BIN_EXE_dsc-apply"))
            .arg("--dsc")
            .arg(dsc)
            .arg("--document")
            .arg(document(sandbox))
            .args(extra),
    )
}

#[test]
fn hands_dsc_the_document_through_config_set() {
    let sandbox = Sandbox::new();
    let dsc = sandbox.answering_stub("bin/dsc", RESULTS);

    let _ = run(&sandbox, &dsc, &[]);

    let document = document(&sandbox).display().to_string();
    assert_eq!(
        sandbox.recorded_args("bin/dsc"),
        Some(
            [
                "--progress-format",
                "none",
                "config",
                "set",
                "--file",
                &document
            ]
            .map(String::from)
            .to_vec()
        ),
    );
}

#[test]
fn reports_each_resource_that_changed() {
    let sandbox = Sandbox::new();
    let dsc = sandbox.answering_stub("bin/dsc", RESULTS);

    let output = run(&sandbox, &dsc, &[]);

    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "dsc: keys changed content\n"
    );
}

#[test]
fn fails_when_dsc_fails() {
    let sandbox = Sandbox::new();
    let dsc = sandbox.failing_stub("bin/dsc", 2);

    let output = run(&sandbox, &dsc, &[]);

    assert!(!output.status.success(), "{output:?}");
}

/* dsc's own exit status, not the empty output a failing dsc leaves behind,
 * is what reports the failure. */
#[test]
fn reports_that_dsc_failed() {
    let sandbox = Sandbox::new();
    let dsc = sandbox.failing_stub("bin/dsc", 2);

    let output = run(&sandbox, &dsc, &[]);

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("dsc config set failed"), "{stderr}");
}

#[test]
fn rejects_a_restart_missing_its_resources_before_running_dsc() {
    let sandbox = Sandbox::new();
    let dsc = sandbox.answering_stub("bin/dsc", RESULTS);

    let _ = run(&sandbox, &dsc, &["--restart", "sshd"]);

    assert_eq!(sandbox.recorded_args("bin/dsc"), None);
}

/* A host without the service, such as one without OpenSSH, has nothing to
 * restart, so the restart is skipped rather than failing the apply. */
#[cfg(windows)]
#[test]
fn leaves_a_service_that_is_not_installed_alone() {
    let sandbox = Sandbox::new();
    let dsc = sandbox.answering_stub("bin/dsc", RESULTS);

    let output = run(
        &sandbox,
        &dsc,
        &["--restart", "dotfiles-no-such-service=keys"],
    );

    assert!(output.status.success(), "{output:?}");
}
