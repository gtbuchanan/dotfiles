//! `up` launches the Terminal app through `am` and probes sshd with
//! `ssh-keyscan`. Both are stubs that share a little state: the `am` stub
//! marks the VM as booting, and the `ssh-keyscan` stub answers once a set
//! number of probes has passed since then, so a test can stage a VM that is
//! already up, boots after a delay, or never comes up.

use crate::support::{TERMINAL_ACTIVITY, VM_NEVER_BOOTS, fixture, lines, run, run_with, touch};

const TERMUX_ACTIVITY: &str = "com.termux/.app.TermuxActivity";

#[test]
fn warns_of_a_timeout_it_cannot_read() {
    let sandbox = fixture();

    let output = run_with(&sandbox, &["up"], &[("AVF_UP_TIMEOUT", "5s")]);

    assert!(String::from_utf8_lossy(&output.stderr).contains("AVF_UP_TIMEOUT=5s"));
}

#[test]
fn leaves_a_running_vm_alone() {
    let sandbox = fixture();
    touch(&sandbox, "vm.up");

    let _ = run(&sandbox, &["up"]);

    assert!(!sandbox.exists("am.log"));
}

#[test]
fn is_silent_when_the_vm_is_running() {
    let sandbox = fixture();
    touch(&sandbox, "vm.up");

    let output = run(&sandbox, &["up"]);

    assert_eq!(
        (output.stdout.as_slice(), output.stderr.as_slice()),
        (&b""[..], &b""[..])
    );
}

/* An open shared connection is one the VM's sshd is still serving. */
#[test]
fn skips_the_probe_while_a_shared_connection_is_open() {
    let sandbox = fixture();
    touch(&sandbox, "master.up");

    let _ = run(&sandbox, &["up"]);

    assert!(!sandbox.exists("keyscan.log"));
}

#[test]
fn launches_the_terminal_app_when_the_vm_is_down() {
    let sandbox = fixture();

    let _ = run(&sandbox, &["up"]);

    assert_eq!(
        lines(&sandbox, "am.log").first().map(String::as_str),
        Some(format!("start -n {TERMINAL_ACTIVITY}").as_str())
    );
}

#[test]
fn waits_for_sshd_to_answer() {
    let sandbox = fixture();

    let output = run_with(&sandbox, &["up"], &[("STUB_BOOT_PROBES", "3")]);

    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn returns_to_termux_once_sshd_answers() {
    let sandbox = fixture();

    let _ = run(&sandbox, &["up"]);

    assert_eq!(
        lines(&sandbox, "am.log").last().map(String::as_str),
        Some(format!("start -n {TERMUX_ACTIVITY}").as_str())
    );
}

#[test]
fn probes_the_endpoint_the_ssh_config_names() {
    let sandbox = fixture();
    touch(&sandbox, "vm.up");

    let _ = run_with(
        &sandbox,
        &["up"],
        &[("STUB_SSH_HOST", "vm.test"), ("STUB_SSH_PORT", "2345")],
    );

    assert_eq!(
        lines(&sandbox, "keyscan.log").first().map(String::as_str),
        Some("-T 2 -p 2345 vm.test")
    );
}

#[test]
fn fails_when_sshd_never_answers() {
    let sandbox = fixture();

    let output = run_with(&sandbox, &["up"], VM_NEVER_BOOTS);

    assert_ne!(output.status.code(), Some(0));
}

/* The Terminal app stays in front so whatever held the VM up, such as a
 * permission prompt, is on screen. */
#[test]
fn leaves_the_terminal_app_in_front_when_sshd_never_answers() {
    let sandbox = fixture();

    let _ = run_with(&sandbox, &["up"], VM_NEVER_BOOTS);

    assert!(!lines(&sandbox, "am.log").contains(&format!("start -n {TERMUX_ACTIVITY}")));
}

#[test]
fn fails_when_the_terminal_app_cannot_be_launched() {
    let sandbox = fixture();

    let output = run_with(
        &sandbox,
        &["up"],
        &[("AVF_UP_TIMEOUT", "1"), ("STUB_AM_EXIT", "2")],
    );

    assert_ne!(output.status.code(), Some(0));
}

/* Termux's am prints its errors on stdout, some with a zero status. */
#[test]
fn stops_probing_when_am_reports_an_error() {
    let sandbox = fixture();

    let _ = run_with(
        &sandbox,
        &["up"],
        &[("AVF_UP_TIMEOUT", "5"), ("STUB_AM_SAYS", "Error type 3")],
    );

    assert_eq!(lines(&sandbox, "keyscan.log").len(), 1);
}

/* An activity Android cannot resolve, as after an app update renames it,
 * will never boot the VM, so there is nothing to wait for. */
#[test]
fn stops_probing_when_the_terminal_app_cannot_be_launched() {
    let sandbox = fixture();

    let _ = run_with(
        &sandbox,
        &["up"],
        &[("AVF_UP_TIMEOUT", "5"), ("STUB_AM_EXIT", "2")],
    );

    assert_eq!(lines(&sandbox, "keyscan.log").len(), 1);
}
