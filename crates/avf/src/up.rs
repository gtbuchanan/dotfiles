//! `avf up`: starts the VM if sshd does not answer, and waits until it does.

use crate::vm::{Vm, shared_connection_open, succeeds, timeout, vm_endpoint};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/* Component names read from the APK's manifest. They are not a public
 * interface, so an app update can rename them; up reports a launch failure
 * rather than waiting on a VM that will never start. */
const TERMINAL_ACTIVITY: &str = "com.android.virtualization.terminal/.new2.ui.MainActivity";
const TERMUX_ACTIVITY: &str = "com.termux/.app.TermuxActivity";

/// ssh-keyscan needs only the server's banner and host keys, so it tells
/// whether sshd answers without authenticating, and so without the agent.
fn sshd_answers(vm: &Vm, host: &str, port: &str) -> bool {
    succeeds(
        Command::new(dotfiles_termux::bin(&vm.prefix, "ssh-keyscan"))
            .args(["-T", "2", "-p", port, host]),
    )
}

/// Termux's am prints its errors on stdout, so the output is checked as well
/// as the status: an error can arrive with a zero status.
fn launch(vm: &Vm, component: &str) -> bool {
    let Ok(output) = Command::new(dotfiles_termux::bin(&vm.prefix, "am"))
        .args(["start", "-n", component])
        .stdin(Stdio::null())
        .output()
    else {
        return false;
    };
    let text = String::from_utf8_lossy(&[output.stdout, output.stderr].concat()).into_owned();
    let launched = output.status.success() && !text.contains("Error");
    if !launched {
        eprint!("{text}");
    }
    launched
}

/// Waits up to `AVF_UP_TIMEOUT` seconds for sshd to answer.
fn wait_for_sshd(vm: &Vm, host: &str, port: &str) -> bool {
    let timeout = timeout("AVF_UP_TIMEOUT", 120);
    let deadline = Instant::now() + Duration::from_secs(timeout);
    while !sshd_answers(vm, host, port) {
        if Instant::now() >= deadline {
            eprintln!(
                "sshd did not answer on {host}:{port} within {timeout}s; check the Terminal app."
            );
            return false;
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    true
}

/// Whether the VM is up, starting it if it isn't.
///
/// The VM keeps running with the Terminal app in the background, so Termux
/// comes back to the front once sshd answers. On a timeout the app stays in
/// front instead, since what held the VM up, such as a permission prompt, is
/// most likely showing there.
#[must_use]
pub fn up(vm: &Vm) -> bool {
    if shared_connection_open(vm) {
        return true;
    }
    let Some((host, port)) = vm_endpoint(vm) else {
        return false;
    };
    if sshd_answers(vm, &host, &port) {
        return true;
    }

    eprintln!("Starting the VM in the Terminal app...");
    if !launch(vm, TERMINAL_ACTIVITY) {
        eprintln!("Could not launch {TERMINAL_ACTIVITY}; an app update may have renamed it.");
        return false;
    }
    if !wait_for_sshd(vm, &host, &port) {
        return false;
    }
    let _ = launch(vm, TERMUX_ACTIVITY);
    true
}
