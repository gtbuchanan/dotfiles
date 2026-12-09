//! `avf provision`: installs Docker and sshfs in the VM when the
//! provisioning script changed since it last ran.

use crate::up::up;
use crate::vm::{Vm, in_vm, local_ssh, succeeds};

/// Runs in the VM with the provisioning script on its stdin. The VM keeps a
/// copy of the script it last ran to completion and runs a new one only when
/// it differs, so provisioning a VM that is up to date costs one round trip.
/// The copy is replaced only once the script succeeds, so a failed run is
/// retried the next time.
const PROVISION_COMMAND: &str = r#"set -e
state=~/.local/state/avf
mkdir -p "$state"
cat >"$state/provision.next"
if cmp -s "$state/provision.next" "$state/provision.sh"; then
  rm "$state/provision.next"
  exit 0
fi
bash "$state/provision.next"
mv "$state/provision.next" "$state/provision.sh"
"#;

/// Starts the VM and provisions it. The exit status.
///
/// A shared connection keeps the groups it logged in with, so once the
/// script grants the docker group, docker would be refused through the open
/// one until it expired. Stopping it sends new sessions through a fresh
/// login, and unlike exiting it, leaves the sessions already riding it
/// running.
#[must_use]
pub fn provision(vm: &Vm) -> i32 {
    if !up(vm) {
        return 1;
    }
    let path = vm.home.join(".local/lib/avf-provision.sh");
    let script = match std::fs::File::open(&path) {
        Ok(script) => script,
        Err(error) => {
            eprintln!("avf: {}: {error}", path.display());
            return 1;
        }
    };
    let status = match in_vm(PROVISION_COMMAND).stdin(script).status() {
        Ok(status) => status,
        Err(error) => {
            eprintln!("avf: ssh: {error}");
            return 1;
        }
    };
    if !status.success() {
        return dotfiles_termux::exit_code(status);
    }
    let _ = succeeds(local_ssh(vm).args(["-O", "stop", "avf"]));
    0
}
