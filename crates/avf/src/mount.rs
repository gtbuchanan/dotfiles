//! `avf mount`: mounts Termux directories in the VM at the same path.

use crate::shell::quote;
use crate::up::up;
use crate::vm::{Vm, in_vm, succeeds, succeeds_showing_errors, timeout};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// Runs in the VM, with the SFTP session on its stdin and stdout. Passive
/// mode has sshfs speak SFTP over those rather than open a connection of its
/// own, so Termux needs no sshd for the VM to reach. -f keeps sshfs, and so
/// the ssh session carrying it, running for as long as the mount.
fn mount_command(dir: &str) -> String {
    format!(
        "set -e\nsudo install -d -o \"$(id -un)\" {dir}\nexec sshfs -f -o passive,allow_other :{dir} {dir}"
    )
}

/// Clears a mount a dead session left in the VM, which refuses every access
/// until it is unmounted, and which `mountpoint` would still report.
fn unmount_command(dir: &str) -> String {
    format!("fusermount3 -uz {dir} 2>/dev/null || true")
}

/// The directory holding one mount's state (its session's pid and log),
/// named for the mounted path so that no two mounts share a file.
fn mount_state(home: &Path, dir: &Path) -> PathBuf {
    let name = dir
        .strip_prefix(home)
        .unwrap_or(dir)
        .to_string_lossy()
        .replace('/', "_");
    home.join(".local/state/avf/mounts").join(name)
}

/// What the VM reports of a mount.
enum Probe {
    Mounted,
    Absent,
    /// ssh failed, which says nothing about the mount.
    Unreachable,
}

/// Asks the VM whether `dir` is mounted. ssh exits 255 for failures of its
/// own; any other failure is `mountpoint`'s, which counts a dead session's
/// mount, one it can't even stat, as absent. Its errors are shown, as for
/// any login to the VM.
fn probe(dir: &str) -> Probe {
    let status = in_vm(&format!("mountpoint -q {dir}"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .status();
    match status.map(|status| status.code()) {
        Ok(Some(0)) => Probe::Mounted,
        Ok(Some(255) | None) | Err(_) => Probe::Unreachable,
        Ok(Some(_)) => Probe::Absent,
    }
}

/// Whether the ssh session recorded for a mount is still running.
fn session_alive(state: &Path) -> bool {
    std::fs::read_to_string(state.join("pid"))
        .is_ok_and(|pid| succeeds(Command::new("kill").args(["-0", pid.trim()])))
}

/// Whether a process's command line, as `ps` shows it, is the session
/// mounting `dir`.
fn mounts(args: &str, dir: &Path) -> bool {
    args.contains("sshfs") && args.contains(&*dir.to_string_lossy())
}

/// Stops the session recorded for mounting `dir`, if one is, and forgets its
/// pid. A mount unmounted lazily while busy keeps its session serving, which
/// the remount would otherwise leave running beside its own, with nothing
/// tracking it. The pid is stopped only while it still runs that session:
/// Android hands a dead session's pid to the next process.
fn stop_recorded_session(state: &Path, dir: &Path) {
    let Ok(pid) = std::fs::read_to_string(state.join("pid")) else {
        return;
    };
    let pid = pid.trim();
    let running = Command::new("ps")
        .args(["-o", "args=", "-p", pid])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .is_ok_and(|output| mounts(&String::from_utf8_lossy(&output.stdout), dir));
    if running {
        let _ = succeeds(Command::new("kill").arg(pid));
    }
    let _ = std::fs::remove_file(state.join("pid"));
}

/// The ssh session carrying the SFTP session that sshfs in the VM mounts,
/// with its pid recorded in `state`. Each end reads the other's output
/// through a pipe of its own, and setsid detaches both from the terminal,
/// which would otherwise take them down on closing; sftp-server exits once
/// the session closes its stdin. sftp-server serves the files as the Termux
/// user, so anything written through the mount, by root in a container
/// included, is owned by that user.
///
/// -u 000 because the VM has applied the creating process's umask before the
/// mode reaches sftp-server, which would otherwise mask it again with the 077
/// it inherits from Termux. A session whose pid can't be recorded is stopped,
/// since no later run could find it.
fn start_session(vm: &Vm, dir: &str, state: &Path) -> std::io::Result<Child> {
    std::fs::create_dir_all(state)?;
    let log = std::fs::File::create(state.join("log"))?;
    let mut server = Command::new("setsid")
        .arg(vm.prefix.join("libexec/sftp-server"))
        .args(["-u", "000"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let (Some(replies), Some(requests)) = (server.stdin.take(), server.stdout.take()) else {
        return Err(std::io::Error::other("sftp-server's pipes are missing"));
    };
    let mut session = Command::new("setsid")
        .args(["ssh", "-T", "avf", &mount_command(dir)])
        .stdin(requests)
        .stdout(replies)
        .stderr(log)
        .spawn()?;
    match std::fs::write(state.join("pid"), format!("{}\n", session.id())) {
        Ok(()) => Ok(session),
        Err(error) => {
            let _ = session.kill();
            let _ = session.wait();
            Err(error)
        }
    }
}

/// Stops a session this run started, and forgets its pid, which no later run
/// should find.
fn stop_session(state: &Path, mut session: Child) {
    let _ = session.kill();
    let _ = session.wait();
    let _ = std::fs::remove_file(state.join("pid"));
}

/// Waits up to `AVF_MOUNT_TIMEOUT` seconds for the VM to report `dir`
/// mounted, giving up at once if the session ends first. A session that
/// outlasts the timeout is stopped: left running, it could finish the mount
/// later or hang, and the next run would start another beside it.
fn wait_for_mount(dir: &Path, quoted: &str, state: &Path, mut session: Child) -> bool {
    let dir = dir.display();
    let timeout = timeout("AVF_MOUNT_TIMEOUT", 30);
    let deadline = Instant::now() + Duration::from_secs(timeout);
    while !matches!(probe(quoted), Probe::Mounted) {
        if !matches!(session.try_wait(), Ok(None)) {
            eprintln!("sshfs stopped before {dir} was mounted in the VM:");
            eprint!(
                "{}",
                std::fs::read_to_string(state.join("log")).unwrap_or_default()
            );
            return false;
        }
        if Instant::now() >= deadline {
            eprintln!("{dir} was not mounted in the VM within {timeout}s.");
            stop_session(state, session);
            return false;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    true
}

/// Whether `dir` is mounted in the VM, mounting it if it isn't.
///
/// A mount lives as long as the ssh session carrying it, but a live pid
/// alone does not prove the session is: Android hands a dead session's pid
/// to the next process. So the VM confirms the mount too, over the shared
/// connection. A mount the VM can't be asked about is left as it is:
/// remounting would tear down one that may be serving.
fn mount_dir(vm: &Vm, dir: &Path) -> bool {
    let state = mount_state(&vm.home, dir);
    let quoted = quote(&dir.to_string_lossy());
    if session_alive(&state) {
        match probe(&quoted) {
            Probe::Mounted => return true,
            Probe::Unreachable => {
                eprintln!(
                    "avf: can't reach the VM to check that {} is mounted",
                    dir.display()
                );
                return false;
            }
            Probe::Absent => {}
        }
    }

    stop_recorded_session(&state, dir);
    /* Before the session starts, so the wait sees only the mount it makes. */
    let _ = succeeds_showing_errors(&mut in_vm(&unmount_command(&quoted)));
    match start_session(vm, &quoted, &state) {
        Ok(session) => wait_for_mount(dir, &quoted, &state, session),
        Err(error) => {
            eprintln!(
                "avf: can't start the session mounting {}: {error}",
                dir.display()
            );
            false
        }
    }
}

/// Starts the VM and mounts each directory a container needs. The exit
/// status.
///
/// Termux directories are mounted in the VM at the same absolute path, so
/// that a bind mount, which the Docker daemon resolves in the VM, names the
/// files it would in Termux. Only what a container needs: the rest of home
/// holds keys and credentials the VM has no use for.
#[must_use]
pub fn mount(vm: &Vm) -> i32 {
    if !up(vm) {
        return 1;
    }
    let _lock = match lock_mounts(&vm.home) {
        Ok(lock) => lock,
        Err(error) => {
            eprintln!("avf: can't lock the mounts: {error}");
            return 1;
        }
    };
    let dirs = [vm.home.join("code")];
    i32::from(!dirs.iter().all(|dir| mount_dir(vm, dir)))
}

/// Holds the mounts to one run until the file is dropped. Two docker commands
/// starting at once would otherwise each find no mount, and the later would
/// tear down the earlier's. The sessions a run starts don't inherit the lock,
/// since Rust opens files close-on-exec, so it ends with the run.
fn lock_mounts(home: &Path) -> std::io::Result<std::fs::File> {
    let dir = home.join(".local/state/avf");
    std::fs::create_dir_all(&dir)?;
    let file = std::fs::File::create(dir.join("mount.lock"))?;
    file.lock()?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::mount_state;
    use std::path::Path;

    #[test]
    fn names_a_mounts_state_for_its_path_under_home() {
        assert_eq!(
            mount_state(Path::new("/h"), Path::new("/h/a/b")),
            Path::new("/h/.local/state/avf/mounts/a_b")
        );
    }
}
