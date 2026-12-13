//! `ssh avf` runs its remote command with bash in the VM. The script
//! `provision` sends is a stand-in that records each run.

use crate::support::{
    TERMINAL_ACTIVITY, VM_NEVER_BOOTS, fixture, home, lines, run, run_with, touch,
};

/* A shared connection keeps the groups it logged in with, so one opened
 * before the docker group was granted would refuse docker until it
 * expired. */
#[test]
fn stops_the_shared_connection_last() {
    let sandbox = fixture();
    touch(&sandbox, "vm.up");
    touch(&sandbox, "master.up");

    let _ = run(&sandbox, &["provision"]);

    assert_eq!(
        lines(&sandbox, "control.log").last().map(String::as_str),
        Some("stop")
    );
}

#[test]
fn succeeds_without_a_shared_connection() {
    let sandbox = fixture();
    touch(&sandbox, "vm.up");

    let output = run(&sandbox, &["provision"]);

    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn runs_the_script_in_the_vm() {
    let sandbox = fixture();
    touch(&sandbox, "vm.up");

    let _ = run(&sandbox, &["provision"]);

    assert_eq!(lines(&sandbox, "provision.log").len(), 1);
}

/* The script checks the VM before each step, so a rerun repairs whatever
 * drifted since the last one. */
#[test]
fn reruns_an_unchanged_script() {
    let sandbox = fixture();
    touch(&sandbox, "vm.up");
    let _ = run(&sandbox, &["provision"]);

    let _ = run(&sandbox, &["provision"]);

    assert_eq!(lines(&sandbox, "provision.log").len(), 2);
}

#[test]
fn fails_when_the_script_fails() {
    let sandbox = fixture();
    touch(&sandbox, "vm.up");

    let output = run_with(&sandbox, &["provision"], &[("STUB_PROVISION_EXIT", "1")]);

    assert_ne!(output.status.code(), Some(0));
}

#[test]
fn fails_without_the_provisioning_script() {
    let sandbox = fixture();
    touch(&sandbox, "vm.up");
    std::fs::remove_file(home(&sandbox, ".local/lib/avf-provision.sh")).unwrap();

    let output = run(&sandbox, &["provision"]);

    assert_ne!(output.status.code(), Some(0));
}

#[test]
fn starts_the_vm_first() {
    let sandbox = fixture();

    let _ = run(&sandbox, &["provision"]);

    assert_eq!(
        lines(&sandbox, "am.log").first().map(String::as_str),
        Some(format!("start -n {TERMINAL_ACTIVITY}").as_str())
    );
}

#[test]
fn stops_when_the_vm_does_not_come_up() {
    let sandbox = fixture();

    let _ = run_with(&sandbox, &["provision"], VM_NEVER_BOOTS);

    assert!(!sandbox.exists("provision.log"));
}
