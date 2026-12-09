//! `avf`: drives the Debian VM of Android's Terminal app, which runs on the
//! Android Virtualization Framework, from Termux over the `avf` host in
//! ~/.ssh/config.
//!
//! The VM shares no filesystem or process space with Termux. Its only way in
//! is sshd on a port the Terminal app forwards to Android's localhost, so
//! getting sshd running is the one step that has to be typed inside the VM;
//! `bootstrap` puts it on the clipboard, and everything after it goes over
//! ssh.
#![cfg(unix)]

mod bootstrap;
mod mount;
mod provision;
mod shell;
mod up;
mod vm;

pub use bootstrap::bootstrap;
pub use mount::mount;
pub use provision::provision;
pub use up::up;
pub use vm::Vm;

pub const USAGE: &str = "\
avf bootstrap   copy the one-time VM setup command to the clipboard
avf up          start the VM if sshd does not answer, and wait until it does
avf provision   start the VM, then install Docker and sshfs in it if the
                provisioning script changed since it last ran
avf mount       start the VM, then mount ~/code in it at the same path if
                it is not mounted already
";
