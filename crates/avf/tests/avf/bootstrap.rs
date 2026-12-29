//! `bootstrap` puts a one-time setup command on the clipboard for the user to
//! paste into the VM, so these tests capture what the clipboard stub received
//! and then run that command with bash in the sandbox's VM: there `sudo` is a
//! stub that records each privileged call instead of running it, and
//! everything unprivileged runs for real against the VM's home.

use crate::support::{PUBKEY, fixture, home, lines, run, run_with, write};
use gtbuchanan_test_utils::Sandbox;
use std::process::Command;

/// Runs the command bootstrap copied as the VM would, with its own home and
/// Debian's default umask, which leaves new files readable by everyone.
pub fn run_in_vm(sandbox: &Sandbox) {
    let command = sandbox.read("clipboard.txt").unwrap_or_default();
    let _ = sandbox.output(
        Command::new("bash")
            .args(["-c", &format!("umask 022\n{command}")])
            .env("HOME", sandbox.root().join("vmhome"))
            .env("PATH", sandbox.path_with("vmbin")),
    );
}

#[test]
fn command_authorizes_the_primary_key() {
    let sandbox = fixture();
    let _ = run(&sandbox, &["bootstrap"]);

    run_in_vm(&sandbox);

    assert_eq!(
        sandbox.read("vmhome/.ssh/authorized_keys"),
        Some(format!("{PUBKEY}\n"))
    );
}

#[test]
fn command_authorizes_a_key_whose_comment_holds_a_quote() {
    let sandbox = fixture();
    let key = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIStub it's me";
    write(&sandbox, "home/.ssh/primary.pub", &format!("{key}\n"));
    let _ = run(&sandbox, &["bootstrap"]);

    run_in_vm(&sandbox);

    assert_eq!(
        sandbox.read("vmhome/.ssh/authorized_keys"),
        Some(format!("{key}\n"))
    );
}

#[test]
fn command_authorizes_the_key_once_when_rerun() {
    let sandbox = fixture();
    let _ = run(&sandbox, &["bootstrap"]);

    run_in_vm(&sandbox);
    run_in_vm(&sandbox);

    assert_eq!(lines(&sandbox, "vmhome/.ssh/authorized_keys"), [PUBKEY]);
}

fn mode(sandbox: &Sandbox, relative: &str) -> Option<u32> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(sandbox.root().join(relative))
        .map(|metadata| metadata.permissions().mode() & 0o777)
        .ok()
}

#[test]
fn command_restricts_the_ssh_directory_to_its_owner() {
    let sandbox = fixture();
    let _ = run(&sandbox, &["bootstrap"]);

    run_in_vm(&sandbox);

    assert_eq!(mode(&sandbox, "vmhome/.ssh"), Some(0o700));
}

#[test]
fn command_restricts_the_authorized_keys_to_their_owner() {
    let sandbox = fixture();
    let _ = run(&sandbox, &["bootstrap"]);

    run_in_vm(&sandbox);

    assert_eq!(mode(&sandbox, "vmhome/.ssh/authorized_keys"), Some(0o600));
}

#[test]
fn command_installs_openssh_server() {
    let sandbox = fixture();
    let _ = run(&sandbox, &["bootstrap"]);

    run_in_vm(&sandbox);

    assert!(lines(&sandbox, "sudo.log").contains(&"apt-get install -y openssh-server".to_owned()));
}

#[test]
fn command_listens_on_the_port_the_ssh_config_names() {
    let sandbox = fixture();
    let _ = run_with(&sandbox, &["bootstrap"], &[("STUB_SSH_PORT", "2345")]);

    run_in_vm(&sandbox);

    assert!(
        lines(&sandbox, "root/etc/ssh/sshd_config.d/avf.conf").contains(&"Port 2345".to_owned())
    );
}

#[test]
fn command_disables_password_logins() {
    let sandbox = fixture();
    let _ = run(&sandbox, &["bootstrap"]);

    run_in_vm(&sandbox);

    assert!(
        lines(&sandbox, "root/etc/ssh/sshd_config.d/avf.conf")
            .contains(&"PasswordAuthentication no".to_owned())
    );
}

#[test]
fn command_restarts_sshd_after_configuring_it() {
    let sandbox = fixture();
    let _ = run(&sandbox, &["bootstrap"]);

    run_in_vm(&sandbox);

    assert_eq!(
        lines(&sandbox, "sudo.log").last().map(String::as_str),
        Some("systemctl restart ssh")
    );
}

#[test]
fn prints_the_command_when_the_clipboard_fails() {
    let sandbox = fixture();

    let output = run_with(&sandbox, &["bootstrap"], &[("STUB_CLIP_EXIT", "1")]);

    assert_eq!(
        Some(String::from_utf8_lossy(&output.stdout).into_owned()),
        sandbox.read("clipboard.txt")
    );
}

#[test]
fn prints_nothing_once_the_command_is_on_the_clipboard() {
    let sandbox = fixture();

    let output = run(&sandbox, &["bootstrap"]);

    assert_eq!(output.stdout, b"");
}

#[test]
fn fails_without_the_primary_public_key() {
    let sandbox = fixture();
    std::fs::remove_file(home(&sandbox, ".ssh/primary.pub")).unwrap();

    let output = run(&sandbox, &["bootstrap"]);

    assert_ne!(output.status.code(), Some(0));
}
