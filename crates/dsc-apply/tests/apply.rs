//! The built `dsc-apply` against a stubbed `dsc`: what it hands `dsc`, what
//! it reports, and how it exits. The decisions behind them are covered by the
//! unit tests.

use gtbuchanan_test_utils::Sandbox;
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

/// A sandbox whose PATH is `visible`, then `hidden`, which holds a
/// `powershell.exe`, with a `dsc` stub that records the PATH it ran with.
fn with_windows_powershell() -> (Sandbox, PathBuf, PathBuf) {
    let sandbox = Sandbox::new();
    let dsc = sandbox.answering_stub("bin/dsc", RESULTS);
    sandbox.record_env("bin/dsc", "PATH");
    let hidden = sandbox.root().join("WindowsPowerShell");
    std::fs::create_dir_all(&hidden).unwrap();
    std::fs::write(hidden.join("powershell.exe"), "").unwrap();
    std::fs::create_dir_all(sandbox.root().join("visible")).unwrap();
    (sandbox, dsc, hidden)
}

/// The directories the `dsc` stub ran with on its PATH, or `None` when it
/// never ran.
fn dsc_path(sandbox: &Sandbox) -> Option<Vec<PathBuf>> {
    let path = sandbox.recorded_env("bin/dsc", "PATH")?;
    Some(std::env::split_paths(&path).collect())
}

/// `dsc-apply` run as `run` does, with `hidden` last on PATH.
fn run_on_path(sandbox: &Sandbox, dsc: &Path, hidden: &Path, extra: &[&str]) -> Output {
    let path = std::env::join_paths([sandbox.root().join("visible").as_path(), hidden]).unwrap();
    sandbox.output(
        Command::new(env!("CARGO_BIN_EXE_dsc-apply"))
            .arg("--dsc")
            .arg(dsc)
            .arg("--document")
            .arg(document(sandbox))
            .args(extra)
            .env("PATH", path),
    )
}

#[test]
fn hides_the_directory_holding_a_hidden_program_from_dsc() {
    let (sandbox, dsc, hidden) = with_windows_powershell();

    let _ = run_on_path(&sandbox, &dsc, &hidden, &["--hide", "powershell.exe"]);

    assert_eq!(
        dsc_path(&sandbox).map(|path| path.contains(&hidden)),
        Some(false)
    );
}

#[test]
fn keeps_the_directories_not_holding_a_hidden_program() {
    let (sandbox, dsc, hidden) = with_windows_powershell();

    let _ = run_on_path(&sandbox, &dsc, &hidden, &["--hide", "powershell.exe"]);

    let visible = sandbox.root().join("visible");
    assert_eq!(
        dsc_path(&sandbox).map(|path| path.contains(&visible)),
        Some(true)
    );
}

#[test]
fn reports_each_directory_it_hid() {
    let (sandbox, dsc, hidden) = with_windows_powershell();

    let output = run_on_path(&sandbox, &dsc, &hidden, &["--hide", "powershell.exe"]);

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(&hidden.display().to_string()), "{stderr}");
}

/* A name that matches nothing, such as one missing its `.exe`, would
 * otherwise bring the extension's cost back without a sign. */
#[test]
fn warns_of_a_hidden_program_no_directory_holds() {
    let (sandbox, dsc, hidden) = with_windows_powershell();

    let output = run_on_path(&sandbox, &dsc, &hidden, &["--hide", "powershell"]);

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("no PATH directory holds powershell"),
        "{stderr}"
    );
}

#[test]
fn hides_nothing_by_default() {
    let (sandbox, dsc, hidden) = with_windows_powershell();

    let _ = run_on_path(&sandbox, &dsc, &hidden, &[]);

    assert_eq!(
        dsc_path(&sandbox).map(|path| path.contains(&hidden)),
        Some(true)
    );
}

#[test]
fn hands_dsc_the_document_through_config_set() {
    let sandbox = Sandbox::new();
    let dsc = sandbox.answering_stub("bin/dsc", RESULTS);

    let _ = run(&sandbox, &dsc, &[]);

    let document = document(&sandbox).display().to_string();
    let args = sandbox.recorded_args("bin/dsc").unwrap_or_default();
    assert!(
        args.ends_with(&["config", "set", "--file", &document].map(String::from)),
        "{args:?}"
    );
}

#[test]
fn turns_off_dscs_progress_bar() {
    let sandbox = Sandbox::new();
    let dsc = sandbox.answering_stub("bin/dsc", RESULTS);

    let _ = run(&sandbox, &dsc, &[]);

    let args = sandbox.recorded_args("bin/dsc").unwrap_or_default();
    assert!(
        args.windows(2)
            .any(|pair| pair == ["--progress-format", "none"]),
        "{args:?}"
    );
}

/* dsc relays a resource's info lines, its progress, only from this level. */
#[test]
fn relays_resource_progress_through_dscs_trace() {
    let sandbox = Sandbox::new();
    let dsc = sandbox.answering_stub("bin/dsc", RESULTS);

    let _ = run(&sandbox, &dsc, &[]);

    let args = sandbox.recorded_args("bin/dsc").unwrap_or_default();
    assert!(
        args.windows(2)
            .any(|pair| pair == ["--trace-level", "info"]),
        "{args:?}"
    );
}

/// A sandbox whose `bin/dsc` traces `lines` to stderr in dsc's JSON format,
/// then reports `RESULTS`.
#[cfg(unix)]
fn tracing(lines: &[(&str, &str)]) -> (Sandbox, PathBuf) {
    let sandbox = Sandbox::new();
    let trace = lines
        .iter()
        .map(|(level, message)| {
            serde_json::json!({ "level": level, "fields": { "message": message } }).to_string()
        })
        .collect::<Vec<_>>()
        .join("\n");
    let dsc = sandbox.recording_stub(
        "bin/dsc",
        &format!("cat >&2 <<'TRACE'\n{trace}\nTRACE\ncat <<'RESULTS'\n{RESULTS}\nRESULTS"),
    );
    (sandbox, dsc)
}

#[cfg(unix)]
#[test]
fn shows_what_a_resource_reports() {
    let (sandbox, dsc) = tracing(&[("INFO", "PID 7: dsc-termux-package: installing proot")]);

    let output = run(&sandbox, &dsc, &[]);

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr
            .lines()
            .any(|line| line == "dsc-termux-package: installing proot"),
        "{stderr}"
    );
}

#[cfg(unix)]
#[test]
fn hides_dscs_own_steps() {
    let (sandbox, dsc) = tracing(&[(
        "INFO",
        "Invoking get 'Dotfiles/Symlink' using 'dsc-symlink'",
    )]);

    let output = run(&sandbox, &dsc, &[]);

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.contains("Invoking get"), "{stderr}");
}

#[cfg(unix)]
#[test]
fn hides_dscs_warning_about_a_program_it_hid() {
    let (sandbox, dsc) = tracing(&[(
        "WARN",
        "Extension 'Ghost/Discover' failed to discover resources: Executable 'ghost' not found for executable 'ghost.exe'",
    )]);

    let output = run(&sandbox, &dsc, &["--hide", "ghost.exe"]);

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.contains("failed to discover"), "{stderr}");
}

#[test]
fn asks_dsc_for_its_trace_as_json() {
    let sandbox = Sandbox::new();
    let dsc = sandbox.answering_stub("bin/dsc", RESULTS);

    let _ = run(&sandbox, &dsc, &[]);

    let args = sandbox.recorded_args("bin/dsc").unwrap_or_default();
    assert!(
        args.windows(2)
            .any(|pair| pair == ["--trace-format", "json"]),
        "{args:?}"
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
