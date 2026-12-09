//! Runs a copy of the built launcher from a sandboxed gh extension directory,
//! against a Termux prefix whose proot stub records its arguments and the CA
//! bundle it was handed. The home holds no gh config unless a test writes
//! one, so nothing is looked up.
#![cfg(unix)]

use dotfiles_test_utils::Sandbox;
use std::path::PathBuf;
use std::process::Command;

const EXTENSION: &str = "home/.local/share/gh/extensions/gh-stack";

fn fixture() -> Sandbox {
    let sandbox = Sandbox::new();
    sandbox.stub(
        "prefix/bin/proot",
        r#"for arg in "$@"; do printf '%s\n' "$arg"; done >"$SANDBOX/proot.args"
printf '%s\n' "${SSL_CERT_FILE-<unset>}" >"$SANDBOX/proot.cert"
exit "${STUB_PROOT_EXIT:-0}"
"#,
    );
    let launcher = sandbox.root().join(EXTENSION).join("gh-stack");
    std::fs::create_dir_all(launcher.parent().unwrap()).unwrap();
    std::fs::copy(env!("CARGO_BIN_EXE_gh-stack"), &launcher).unwrap();
    sandbox
}

fn gh_stack(sandbox: &Sandbox, args: &[&str]) -> Command {
    let mut command = Command::new(sandbox.root().join(EXTENSION).join("gh-stack"));
    command
        .args(args)
        .env_remove("SSL_CERT_FILE")
        .env_remove("GH_CONFIG_DIR")
        .env_remove("XDG_CONFIG_HOME")
        .env("HOME", sandbox.root().join("home"))
        .env("TERMUX__PREFIX", sandbox.root().join("prefix"))
        .env("TMPDIR", sandbox.root().join("tmp"));
    command
}

fn proot_args(sandbox: &Sandbox) -> Vec<String> {
    sandbox
        .read("proot.args")
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

fn release(sandbox: &Sandbox) -> PathBuf {
    sandbox.root().join(EXTENSION).join("gh-stack-linux-arm64")
}

#[test]
fn runs_the_release_beside_it_with_the_arguments() {
    let sandbox = fixture();

    let _ = sandbox.output(&mut gh_stack(&sandbox, &["view", "--json"]));

    let args = proot_args(&sandbox);
    let release = release(&sandbox).display().to_string();
    assert_eq!(
        args.iter().rev().take(3).rev().collect::<Vec<_>>(),
        [&release, "view", "--json"]
    );
}

fn write_config(sandbox: &Sandbox, relative: &str, hosts_yml: &str) {
    let config = sandbox.root().join(relative).join("hosts.yml");
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    std::fs::write(config, hosts_yml).unwrap();
}

fn hosts_binding(sandbox: &Sandbox) -> String {
    format!(
        "{}:/etc/hosts",
        sandbox.root().join("tmp/dotfiles-hosts/gh-stack").display()
    )
}

#[test]
fn binds_only_termux_resolv_conf_without_gh_config() {
    let sandbox = fixture();

    let _ = sandbox.output(&mut gh_stack(&sandbox, &[]));

    assert_eq!(
        proot_args(&sandbox),
        [
            "-b".to_owned(),
            format!(
                "{}:/etc/resolv.conf",
                sandbox.root().join("prefix/etc/resolv.conf").display()
            ),
            release(&sandbox).display().to_string(),
        ]
    );
}

#[test]
fn resolves_the_servers_gh_knows_into_a_hosts_file() {
    let sandbox = fixture();
    write_config(&sandbox, "home/.config/gh", "localhost:\n    user: me\n");

    let _ = sandbox.output(&mut gh_stack(&sandbox, &[]));

    assert_eq!(
        proot_args(&sandbox)[..2],
        ["-b".to_owned(), hosts_binding(&sandbox)]
    );
}

#[test]
fn reads_gh_config_dir() {
    let sandbox = fixture();
    write_config(&sandbox, "gh-config", "localhost:\n");

    let _ = sandbox
        .output(gh_stack(&sandbox, &[]).env("GH_CONFIG_DIR", sandbox.root().join("gh-config")));

    assert_eq!(
        proot_args(&sandbox)[..2],
        ["-b".to_owned(), hosts_binding(&sandbox)]
    );
}

#[test]
fn reads_xdg_config_home() {
    let sandbox = fixture();
    write_config(&sandbox, "xdg/gh", "localhost:\n");

    let _ =
        sandbox.output(gh_stack(&sandbox, &[]).env("XDG_CONFIG_HOME", sandbox.root().join("xdg")));

    assert_eq!(
        proot_args(&sandbox)[..2],
        ["-b".to_owned(), hosts_binding(&sandbox)]
    );
}

#[test]
fn names_termux_ca_bundle() {
    let sandbox = fixture();

    let _ = sandbox.output(&mut gh_stack(&sandbox, &[]));

    assert_eq!(
        sandbox.read("proot.cert").unwrap_or_default().trim_end(),
        sandbox
            .root()
            .join("prefix/etc/tls/cert.pem")
            .display()
            .to_string()
    );
}

#[test]
fn keeps_the_callers_ca_bundle() {
    let sandbox = fixture();

    let _ = sandbox.output(gh_stack(&sandbox, &[]).env("SSL_CERT_FILE", "/mine.pem"));

    assert_eq!(
        sandbox.read("proot.cert").unwrap_or_default(),
        "/mine.pem\n"
    );
}

#[test]
fn exits_with_the_release_status() {
    let sandbox = fixture();

    let output = sandbox.output(gh_stack(&sandbox, &[]).env("STUB_PROOT_EXIT", "3"));

    assert_eq!(output.status.code(), Some(3));
}

#[test]
fn skips_an_empty_gh_config_dir() {
    let sandbox = fixture();
    write_config(&sandbox, "home/.config/gh", "localhost:\n");

    let _ = sandbox.output(gh_stack(&sandbox, &[]).env("GH_CONFIG_DIR", ""));

    assert_eq!(
        proot_args(&sandbox)[..2],
        ["-b".to_owned(), hosts_binding(&sandbox)]
    );
}
