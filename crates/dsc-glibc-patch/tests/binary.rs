//! Runs the built `dsc-glibc-patch` with its prefix in a sandbox and a stub
//! `grun` on PATH: what the binary wires together, while the library's
//! tests drive each decision through a fake machine and grun.

use gtbuchanan_test_utils::Sandbox;
use std::process::{Command, Output};

/// An instance naming the file `tool` in `sandbox`.
fn instance(sandbox: &Sandbox) -> String {
    serde_json::json!({"path": sandbox.root().join("tool")}).to_string()
}

/// Runs the binary with `sandbox` as its Termux prefix.
fn run(sandbox: &Sandbox, operation: &str) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dsc-glibc-patch"));
    command
        .args([operation, "--input", &instance(sandbox)])
        .env("PATH", sandbox.path_with("bin"))
        .env("TERMUX__PREFIX", sandbox.root());
    sandbox.output(&mut command)
}

#[test]
fn reports_no_termux_prefix() {
    let sandbox = Sandbox::new();
    let mut command = Command::new(env!("CARGO_BIN_EXE_dsc-glibc-patch"));
    command
        .args(["get", "--input", &instance(&sandbox)])
        .env_remove("TERMUX__PREFIX")
        .env_remove("PREFIX");

    let output = sandbox.output(&mut command);

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        stderr.lines().last(),
        Some("dsc-glibc-patch: neither TERMUX__PREFIX nor PREFIX is set"),
        "{stderr}"
    );
}

#[cfg(not(target_arch = "aarch64"))]
#[test]
fn reports_no_loader_for_this_machine() {
    let sandbox = Sandbox::new();

    let output = run(&sandbox, "get");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains(&format!(
            "glibc-runner has no loader for {}",
            std::env::consts::ARCH
        )),
        "{stderr}"
    );
}

/// A 64-bit little-endian ELF binary naming `interpreter`, with one
/// program header pointing at it.
#[cfg(target_arch = "aarch64")]
fn naming(interpreter: &str) -> Vec<u8> {
    const HEADER: u16 = 64;
    const PHENT: u16 = 56;
    const PT_INTERP: u32 = 3;
    let mut path = interpreter.as_bytes().to_vec();
    path.push(0);
    let mut bytes = vec![0u8; usize::from(HEADER)];
    bytes[..4].copy_from_slice(b"\x7fELF");
    bytes[4] = 2;
    bytes[5] = 1;
    bytes[6] = 1;
    bytes[0x14] = 1;
    bytes[0x20..0x28].copy_from_slice(&u64::from(HEADER).to_le_bytes());
    bytes[0x34..0x36].copy_from_slice(&HEADER.to_le_bytes());
    bytes[0x36..0x38].copy_from_slice(&PHENT.to_le_bytes());
    bytes[0x38..0x3a].copy_from_slice(&1u16.to_le_bytes());
    let mut header = vec![0u8; usize::from(PHENT)];
    header[..4].copy_from_slice(&PT_INTERP.to_le_bytes());
    header[8..16].copy_from_slice(&u64::from(HEADER + PHENT).to_le_bytes());
    header[32..40].copy_from_slice(&u64::try_from(path.len()).expect("fits").to_le_bytes());
    bytes.extend(header);
    bytes.extend(path);
    bytes
}

#[cfg(target_arch = "aarch64")]
#[test]
fn tests_a_binary_naming_the_prefix_s_loader_as_in_state() {
    let sandbox = Sandbox::new();
    let loader = sandbox.root().join("glibc/lib/ld-linux-aarch64.so.1");
    std::fs::write(
        sandbox.root().join("tool"),
        naming(&loader.display().to_string()),
    )
    .expect("the binary");

    let output = run(&sandbox, "test");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(r#""_inDesiredState":true"#), "{stdout}");
}

#[cfg(target_arch = "aarch64")]
#[test]
fn patches_the_binary_through_grun() {
    let sandbox = Sandbox::new();
    let tool = sandbox.root().join("tool");
    std::fs::write(&tool, naming("/lib/ld-linux-aarch64.so.1")).expect("the binary");
    let _ = sandbox.answering_stub("bin/grun", "");

    let _ = run(&sandbox, "set");

    assert_eq!(
        sandbox.recorded_args("bin/grun"),
        Some(vec!["-c".to_owned(), tool.display().to_string()])
    );
}

#[cfg(target_arch = "aarch64")]
#[test]
fn reports_grun_failing() {
    let sandbox = Sandbox::new();
    std::fs::write(
        sandbox.root().join("tool"),
        naming("/lib/ld-linux-aarch64.so.1"),
    )
    .expect("the binary");
    let _ = sandbox.failing_stub("bin/grun", 1);

    let output = run(&sandbox, "set");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        stderr.lines().last(),
        Some("dsc-glibc-patch: grun -c failed: "),
        "{stderr}"
    );
}

#[cfg(target_arch = "aarch64")]
#[test]
fn reports_no_grun_to_run() {
    let sandbox = Sandbox::new();
    std::fs::write(
        sandbox.root().join("tool"),
        naming("/lib/ld-linux-aarch64.so.1"),
    )
    .expect("the binary");
    let mut command = Command::new(env!("CARGO_BIN_EXE_dsc-glibc-patch"));
    command
        .args(["set", "--input", &instance(&sandbox)])
        .env("PATH", sandbox.root().join("bin"))
        .env("TERMUX__PREFIX", sandbox.root());

    let output = sandbox.output(&mut command);

    let stderr = String::from_utf8_lossy(&output.stderr);
    let last = stderr.lines().last().unwrap_or_default();
    assert!(
        last.starts_with("dsc-glibc-patch: couldn't run grun: "),
        "{stderr}"
    );
}

#[test]
fn prints_its_manifest() {
    let sandbox = Sandbox::new();
    let output =
        sandbox.output(Command::new(env!("CARGO_BIN_EXE_dsc-glibc-patch")).arg("manifest"));
    let manifest: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("the manifest as JSON");
    // The crate's version is redacted so a release doesn't rewrite the snapshot.
    insta::assert_json_snapshot!(manifest, {".version" => "[version]"});
}
