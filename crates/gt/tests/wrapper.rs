//! Runs the built wrapper against a sandbox: a Termux prefix whose proot stub
//! records its arguments and the environment it saw, an agent script that
//! exports a socket and records that it ran, and an empty home.
#![cfg(unix)]

use dotfiles_test_utils::Sandbox;
use std::process::{Command, Output};

fn fixture() -> Sandbox {
    let sandbox = Sandbox::new();
    let _ = sandbox.recording_stub(
        "prefix/bin/proot",
        r#"printf '%s\n' "${SSH_AUTH_SOCK-<unset>}" >"$SANDBOX/proot.sock"
printf '%s\n' "${SSL_CERT_FILE-<unset>}" >"$SANDBOX/proot.cert"
exit "${STUB_PROOT_EXIT:-0}"
"#,
    );
    let script = sandbox.root().join("prefix/libexec/source-ssh-agent.sh");
    std::fs::create_dir_all(script.parent().unwrap()).unwrap();
    std::fs::write(
        &script,
        r#"echo sourced >>"$SANDBOX/agent.log"
export SSH_AUTH_SOCK="$SANDBOX/agent.socket"
"#,
    )
    .unwrap();
    std::fs::create_dir_all(sandbox.root().join("home")).unwrap();
    sandbox
}

fn gt(sandbox: &Sandbox, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_gt"));
    command
        .args(args)
        .env_remove("SSL_CERT_FILE")
        .env_remove("SSH_AUTH_SOCK")
        .env_remove("XDG_CONFIG_HOME")
        .env("TERMUX__PREFIX", sandbox.root().join("prefix"))
        .env("HOME", sandbox.root().join("home"))
        .env("TMPDIR", sandbox.root().join("tmp"));
    command
}

fn run(sandbox: &Sandbox, command: &mut Command) -> Output {
    sandbox.output(command)
}

fn owned(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

#[test]
fn runs_the_installed_gt_under_proot_with_the_resolver_bound() {
    let sandbox = fixture();
    let root = sandbox.root().display().to_string();

    run(
        &sandbox,
        &mut gt(&sandbox, &["pr", "view", "1", "--json", "number,title"]),
    );

    assert_eq!(
        sandbox.recorded_args("prefix/bin/proot"),
        Some(owned(&[
            "-b",
            &format!("{root}/prefix/etc/resolv.conf:/etc/resolv.conf"),
            &format!("{root}/home/.local/share/gitea-cli/release/gt"),
            "pr",
            "view",
            "1",
            "--json",
            "number,title",
        ])),
    );
}

#[test]
fn points_ssl_cert_file_at_the_termux_bundle() {
    let sandbox = fixture();

    run(&sandbox, &mut gt(&sandbox, &["auth", "status"]));

    assert_eq!(
        sandbox.read("proot.cert"),
        Some(format!(
            "{}/prefix/etc/tls/cert.pem\n",
            sandbox.root().display()
        )),
    );
}

#[test]
fn keeps_an_ssl_cert_file_the_caller_set() {
    let sandbox = fixture();

    run(
        &sandbox,
        gt(&sandbox, &["auth", "status"]).env("SSL_CERT_FILE", "/custom/ca.pem"),
    );

    assert_eq!(
        sandbox.read("proot.cert").as_deref(),
        Some("/custom/ca.pem\n")
    );
}

#[test]
fn runs_gt_with_the_agent_socket_from_the_agent_script() {
    let sandbox = fixture();

    run(&sandbox, &mut gt(&sandbox, &["auth", "status"]));

    assert_eq!(
        sandbox.read("proot.sock"),
        Some(format!("{}/agent.socket\n", sandbox.root().display())),
    );
}

#[test]
fn ensures_the_agent_once_per_invocation() {
    let sandbox = fixture();

    run(&sandbox, &mut gt(&sandbox, &["auth", "status"]));

    assert_eq!(sandbox.read("agent.log").as_deref(), Some("sourced\n"));
}

#[test]
fn exits_with_the_status_of_gt() {
    let sandbox = fixture();

    let output = run(
        &sandbox,
        gt(&sandbox, &["auth", "status"]).env("STUB_PROOT_EXIT", "4"),
    );

    assert_eq!(output.status.code(), Some(4));
}

#[test]
fn resolves_the_servers_gt_knows_into_a_hosts_file() {
    let sandbox = fixture();
    let config = sandbox.root().join("home/.config/gitea-cli/hosts.yml");
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    std::fs::write(
        &config,
        "hosts:\n    https://localhost:3000:\n        users: {}\n",
    )
    .unwrap();

    run(&sandbox, &mut gt(&sandbox, &["auth", "status"]));

    let args = sandbox
        .recorded_args("prefix/bin/proot")
        .unwrap_or_default();
    assert_eq!(
        args.get(..2),
        Some(
            &owned(&[
                "-b",
                &format!(
                    "{}/tmp/dotfiles-hosts/gt:/etc/hosts",
                    sandbox.root().display()
                ),
            ])[..]
        )
    );
}
