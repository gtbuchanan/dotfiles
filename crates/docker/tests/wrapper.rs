//! Runs the built wrapper against a sandbox: a Termux prefix whose docker stub
//! records its arguments and `DOCKER_HOST`, and an `avf` stub on PATH that
//! records each call.
#![cfg(unix)]

use gtbuchanan_test_utils::Sandbox;
use std::process::{Command, Output};

fn fixture() -> Sandbox {
    let sandbox = Sandbox::new();
    let _ = sandbox.recording_stub(
        "prefix/bin/docker",
        r#"printf '%s\n' "${DOCKER_HOST-<unset>}" >"$SANDBOX/docker.host"
exit "${STUB_DOCKER_EXIT:-0}"
"#,
    );
    sandbox.stub(
        "bin/avf",
        r#"printf '%s\n' "$*" >>"$SANDBOX/avf.log"
exit "${STUB_AVF_EXIT:-0}"
"#,
    );
    sandbox
}

fn docker(sandbox: &Sandbox, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_docker"));
    command
        .args(args)
        .env_remove("DOCKER_HOST")
        .env_remove("DOCKER_CONTEXT")
        .env("TERMUX__PREFIX", sandbox.root().join("prefix"))
        .env("PATH", sandbox.path_with("bin"));
    command
}

fn run(sandbox: &Sandbox, command: &mut Command) -> Output {
    sandbox.output(command)
}

#[test]
fn points_docker_at_the_vm() {
    let sandbox = fixture();

    run(&sandbox, &mut docker(&sandbox, &["ps"]));

    assert_eq!(sandbox.read("docker.host").as_deref(), Some("ssh://avf\n"));
}

#[test]
fn mounts_code_in_the_vm_before_docker_runs() {
    let sandbox = fixture();

    run(&sandbox, &mut docker(&sandbox, &["ps"]));

    assert_eq!(sandbox.read("avf.log").as_deref(), Some("mount\n"));
}

#[test]
fn passes_arguments_to_the_prefix_docker_verbatim() {
    let sandbox = fixture();

    run(
        &sandbox,
        &mut docker(
            &sandbox,
            &["run", "--rm", "busybox", "sh", "-c", "echo \"two words\""],
        ),
    );

    assert_eq!(
        sandbox.recorded_args("prefix/bin/docker"),
        Some(vec![
            "run".into(),
            "--rm".into(),
            "busybox".into(),
            "sh".into(),
            "-c".into(),
            r#"echo "two words""#.into()
        ]),
    );
}

#[test]
fn keeps_a_docker_host_already_set() {
    let sandbox = fixture();

    run(
        &sandbox,
        docker(&sandbox, &["ps"]).env("DOCKER_HOST", "tcp://elsewhere:2375"),
    );

    assert_eq!(
        sandbox.read("docker.host").as_deref(),
        Some("tcp://elsewhere:2375\n")
    );
}

#[test]
fn leaves_the_vm_alone_when_another_host_is_set() {
    let sandbox = fixture();

    run(
        &sandbox,
        docker(&sandbox, &["ps"]).env("DOCKER_HOST", "tcp://elsewhere:2375"),
    );

    assert!(!sandbox.exists("avf.log"));
}

#[test]
fn leaves_the_vm_alone_when_the_host_set_is_not_utf8() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    let sandbox = fixture();

    run(
        &sandbox,
        docker(&sandbox, &["ps"]).env("DOCKER_HOST", OsStr::from_bytes(b"ssh://h\xff")),
    );

    assert!(!sandbox.exists("avf.log"));
}

// DOCKER_HOST would override the context, which docker only warns about.
#[test]
fn sets_no_docker_host_under_a_chosen_context() {
    let sandbox = fixture();

    run(
        &sandbox,
        docker(&sandbox, &["ps"]).env("DOCKER_CONTEXT", "elsewhere"),
    );

    assert_eq!(sandbox.read("docker.host").as_deref(), Some("<unset>\n"));
}

#[test]
fn leaves_the_vm_alone_under_a_chosen_context() {
    let sandbox = fixture();

    run(
        &sandbox,
        docker(&sandbox, &["ps"]).env("DOCKER_CONTEXT", "elsewhere"),
    );

    assert!(!sandbox.exists("avf.log"));
}

#[test]
fn skips_docker_when_the_vm_does_not_come_up() {
    let sandbox = fixture();

    run(
        &sandbox,
        docker(&sandbox, &["ps"]).env("STUB_AVF_EXIT", "1"),
    );

    assert_eq!(sandbox.recorded_args("prefix/bin/docker"), None);
}

#[test]
fn exits_with_the_status_of_avf_when_the_vm_does_not_come_up() {
    let sandbox = fixture();

    let output = run(
        &sandbox,
        docker(&sandbox, &["ps"]).env("STUB_AVF_EXIT", "3"),
    );

    assert_eq!(output.status.code(), Some(3));
}

#[test]
fn exits_with_the_status_of_docker() {
    let sandbox = fixture();

    let output = run(
        &sandbox,
        docker(&sandbox, &["ps"]).env("STUB_DOCKER_EXIT", "125"),
    );

    assert_eq!(output.status.code(), Some(125));
}
