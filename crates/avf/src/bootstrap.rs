//! `avf bootstrap`: copies the one-time VM setup command to the clipboard.

use crate::shell::quote;
use crate::vm::{Vm, vm_endpoint};
use std::io::Write;
use std::process::{Command, Stdio};

/// A single line for the user to paste into the VM's shell. It runs in a
/// subshell under errexit, so a failed step stops the rest without closing
/// the terminal it was pasted into, and every step is safe to repeat.
///
/// The drop-in turns password logins off because the forwarded port is open
/// to every app on the phone, not only to Termux.
fn bootstrap_command(key: &str, port: &str) -> String {
    let key = quote(key);
    let steps = [
        "sudo apt-get update".to_owned(),
        "sudo apt-get install -y openssh-server".to_owned(),
        format!(
            r"printf 'Port %s\nPasswordAuthentication no\n' {} | sudo tee /etc/ssh/sshd_config.d/avf.conf >/dev/null",
            quote(port)
        ),
        "mkdir -p ~/.ssh".to_owned(),
        "chmod 700 ~/.ssh".to_owned(),
        format!(
            r"grep -qxF {key} ~/.ssh/authorized_keys 2>/dev/null || printf '%s\n' {key} >>~/.ssh/authorized_keys"
        ),
        "chmod 600 ~/.ssh/authorized_keys".to_owned(),
        "sudo systemctl restart ssh".to_owned(),
    ];
    format!("(set -e;{})", steps.join(";"))
}

/// Whether `text` reached the clipboard.
fn copy(text: &str) -> bool {
    let Ok(mut clipboard) = Command::new("termux-clipboard-set")
        .stdin(Stdio::piped())
        .spawn()
    else {
        return false;
    };
    let written = clipboard
        .stdin
        .take()
        .is_some_and(|mut stdin| writeln!(stdin, "{text}").is_ok());
    clipboard.wait().is_ok_and(|status| status.success()) && written
}

/// Puts the setup command on the clipboard, or prints it when the clipboard
/// can't be reached. The exit status.
#[must_use]
pub fn bootstrap(vm: &Vm) -> i32 {
    let path = vm.home.join(".ssh/primary.pub");
    let key = match std::fs::read_to_string(&path) {
        Ok(key) => key,
        Err(error) => {
            eprintln!("avf: {}: {error}", path.display());
            return 1;
        }
    };
    let Some((_, port)) = vm_endpoint(vm) else {
        return 1;
    };
    let command = bootstrap_command(key.trim_end_matches('\n'), &port);

    if copy(&command) {
        eprintln!("Copied the VM bootstrap command to the clipboard.");
    } else {
        eprintln!("Could not reach the clipboard; copy this command instead:");
        println!("{command}");
    }
    eprintln!(
        "Paste it into the Terminal app's shell, allow forwarding port {port} when\n\
         asked, then check the connection from Termux with: ssh avf true"
    );
    0
}
