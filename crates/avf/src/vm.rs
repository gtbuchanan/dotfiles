//! The VM as Termux reaches it: the `avf` host in ~/.ssh/config.

use std::path::PathBuf;
use std::process::{Command, Stdio};

/// Where avf finds Termux and the files it keeps under home.
pub struct Vm {
    pub prefix: PathBuf,
    pub home: PathBuf,
}

/// Whether `command` succeeds, run with no input and its output discarded.
pub fn succeeds(command: &mut Command) -> bool {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// Whether `command` succeeds, run with no input and its output discarded,
/// but its errors shown: those of a login to the VM are what the ssh wrapper
/// and ssh report, such as a changed host key.
pub fn succeeds_showing_errors(command: &mut Command) -> bool {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// `name`'s value in seconds, or `default` when it is unset or unreadable,
/// which it warns of.
pub fn timeout(name: &str, default: u64) -> u64 {
    let Some(value) = std::env::var_os(name) else {
        return default;
    };
    value
        .to_str()
        .and_then(|value| value.parse().ok())
        .unwrap_or_else(|| {
            eprintln!(
                "avf: ignoring {name}={}, which is not a whole number of seconds; waiting {default}s",
                value.to_string_lossy()
            );
            default
        })
}

/// Termux's own ssh, run by prefix path: the ssh wrapper starts the agent
/// first, which the calls that only ask about the host do not need, and
/// which can prompt for a fingerprint.
pub fn local_ssh(vm: &Vm) -> Command {
    Command::new(dotfiles_termux::bin(&vm.prefix, "ssh"))
}

/// `command` run in the VM, through the ssh wrapper on PATH, which starts
/// the agent the login needs.
pub fn in_vm(command: &str) -> Command {
    let mut ssh = Command::new("ssh");
    ssh.args(["-T", "avf", command]);
    ssh
}

/// The host and port `ssh -G avf` resolved, from its output.
pub fn endpoint(config: &str) -> Option<(&str, &str)> {
    let value = |key: &str| {
        config.lines().find_map(|line| {
            line.split_once(' ')
                .filter(|(name, _)| *name == key)
                .map(|(_, value)| value)
        })
    };
    value("hostname").zip(value("port"))
}

/// The host and port of sshd, from the host entry rather than a copy of it
/// here, so the VM listens wherever ssh will connect. -T because ssh
/// otherwise warns about the tty it will not get, even under -G.
pub fn vm_endpoint(vm: &Vm) -> Option<(String, String)> {
    let output = local_ssh(vm)
        .args(["-T", "-G", "avf"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok();
    let config = output.map(|output| String::from_utf8_lossy(&output.stdout).into_owned());
    let found = config
        .as_deref()
        .and_then(endpoint)
        .map(|(host, port)| (host.to_owned(), port.to_owned()));
    if found.is_none() {
        eprintln!("avf: ssh -G avf named no host and port");
    }
    found
}

/// The host entry shares one connection between ssh sessions. While it is
/// open, sshd is serving it, and asking costs a call on a local socket
/// instead of a TCP handshake with the VM.
pub fn shared_connection_open(vm: &Vm) -> bool {
    succeeds(local_ssh(vm).args(["-O", "check", "avf"]))
}

#[cfg(test)]
mod tests {
    use super::endpoint;

    #[test]
    fn reads_the_host_and_port_ssh_resolved() {
        assert_eq!(
            endpoint("user droid\nhostname localhost\nport 2222\n"),
            Some(("localhost", "2222"))
        );
    }

    #[test]
    fn reads_no_endpoint_without_a_port() {
        assert_eq!(endpoint("hostname localhost\n"), None);
    }
}
