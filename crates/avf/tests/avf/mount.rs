//! `mount` pipes Termux's `sftp-server` into `ssh avf sshfs` and leaves the
//! pair running. The `sftp-server` stub echoes, and the `sshfs` stub marks
//! the directory it mounts and then holds the pipeline open for as long as
//! that mark exists, so removing it is how a test ends a mount, and dropping
//! the sandbox ends any mount a test left running.

use crate::support::{TERMINAL_ACTIVITY, fixture, home, lines, run_with, touch, write};
use gtbuchanan_test_utils::Sandbox;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, Instant};

/* As long as the default, so that a mount slowed by its stubs never times
 * out: an endpoint scanner can hold each stub's first run for a few hundred
 * milliseconds, and the scans queue behind the suite's parallel tests. A
 * test that does wait out the timeout still fails, only more slowly. */
const MOUNT_TIMEOUT: u64 = 30;

fn mount(sandbox: &Sandbox, envs: &[(&str, &str)]) -> Output {
    let timeout = MOUNT_TIMEOUT.to_string();
    let envs: Vec<_> = std::iter::once(("AVF_MOUNT_TIMEOUT", timeout.as_str()))
        .chain(envs.iter().copied())
        .collect();
    run_with(sandbox, &["mount"], &envs)
}

/// The mark the sshfs stub keeps for a directory while it is mounted.
fn mount_flag(sandbox: &Sandbox, dir: &Path) -> PathBuf {
    sandbox.root().join(format!(
        "mounted{}",
        dir.display().to_string().replace('/', "_")
    ))
}

fn code(sandbox: &Sandbox) -> String {
    home(sandbox, "code").display().to_string()
}

/// How many times sshfs was started for ~/code.
fn code_mounts(sandbox: &Sandbox) -> usize {
    let needle = format!(":{} ", code(sandbox));
    lines(sandbox, "sshfs.log")
        .iter()
        .filter(|line| line.contains(&needle))
        .count()
}

fn alive(pid: &str) -> bool {
    Command::new("kill")
        .args(["-0", pid])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// Ends the mount and waits, up to 10s, for the session `mount` recorded to
/// exit, since the stub returning does not mean that process is gone yet.
fn end_mount(sandbox: &Sandbox) {
    let pid = sandbox
        .read("home/.local/state/avf/mounts/code/pid")
        .unwrap_or_default();
    let _ = std::fs::remove_file(mount_flag(sandbox, &home(sandbox, "code")));
    let deadline = Instant::now() + Duration::from_secs(10);
    while alive(pid.trim()) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn mounts_code_at_the_same_path_in_the_vm() {
    let sandbox = fixture();
    touch(&sandbox, "vm.up");

    let _ = mount(&sandbox, &[]);

    let code = code(&sandbox);
    assert!(
        sandbox
            .read("sshfs.log")
            .unwrap_or_default()
            .contains(&format!(":{code} {code}"))
    );
}

/* The VM has already applied the creating process's umask by the time a
 * mode reaches sftp-server, so a mask of the server's own, inherited from
 * Termux, would narrow it a second time. */
#[test]
fn has_sftp_server_apply_no_umask_of_its_own() {
    let sandbox = fixture();
    touch(&sandbox, "vm.up");

    let _ = mount(&sandbox, &[]);

    assert_eq!(lines(&sandbox, "sftp-server.log"), ["-u 000"]);
}

/* The Docker daemon that bind-mounts from it runs as root. */
#[test]
fn lets_other_users_through() {
    let sandbox = fixture();
    touch(&sandbox, "vm.up");

    let _ = mount(&sandbox, &[]);

    assert!(
        sandbox
            .read("sshfs.log")
            .unwrap_or_default()
            .contains("allow_other")
    );
}

#[test]
fn gives_the_user_the_mountpoint() {
    let sandbox = fixture();
    touch(&sandbox, "vm.up");
    let user = String::from_utf8(Command::new("id").arg("-un").output().unwrap().stdout).unwrap();

    let _ = mount(&sandbox, &[]);

    assert!(lines(&sandbox, "sudo.log").contains(&format!(
        "install -d -o {} {}",
        user.trim(),
        code(&sandbox)
    )));
}

/* A session that died leaves its mount behind, which refuses every access
 * until it is unmounted. */
#[test]
fn clears_a_mount_left_by_a_dead_session() {
    let sandbox = fixture();
    touch(&sandbox, "vm.up");

    let _ = mount(&sandbox, &[]);

    assert_eq!(
        lines(&sandbox, "fusermount.log"),
        [format!("-uz {}", code(&sandbox))]
    );
}

/* Docker would otherwise bind the empty mountpoint. */
#[test]
fn waits_until_the_vm_has_mounted() {
    let sandbox = fixture();
    touch(&sandbox, "vm.up");

    let _ = mount(&sandbox, &[("STUB_SSHFS_DELAY", "1")]);

    assert!(mount_flag(&sandbox, &home(&sandbox, "code")).exists());
}

#[test]
fn leaves_a_live_mount_alone() {
    let sandbox = fixture();
    touch(&sandbox, "vm.up");
    let _ = mount(&sandbox, &[]);

    let _ = mount(&sandbox, &[]);

    assert_eq!(code_mounts(&sandbox), 1);
}

/* ssh failing says nothing about the mount, and remounting would tear down
 * one that is serving. */
#[test]
fn leaves_a_mount_alone_when_ssh_cannot_check_it() {
    let sandbox = fixture();
    touch(&sandbox, "vm.up");
    let _ = mount(&sandbox, &[]);

    let _ = mount(&sandbox, &[("STUB_SSH_FAILS_FOR", "mountpoint")]);

    assert_eq!(code_mounts(&sandbox), 1);
}

/* Two docker commands starting at once would otherwise each find no mount,
 * and the later would tear down the earlier's. */
#[test]
fn mounts_once_for_runs_that_start_together() {
    let sandbox = fixture();
    touch(&sandbox, "vm.up");

    std::thread::scope(|scope| {
        let runs = [(); 2].map(|()| scope.spawn(|| mount(&sandbox, &[("STUB_SSHFS_DELAY", "1")])));
        for run in runs {
            let _ = run.join();
        }
    });

    assert_eq!(code_mounts(&sandbox), 1);
}

#[test]
fn mounts_again_once_the_mount_has_ended() {
    let sandbox = fixture();
    touch(&sandbox, "vm.up");
    let _ = mount(&sandbox, &[]);
    end_mount(&sandbox);

    let _ = mount(&sandbox, &[]);

    assert_eq!(code_mounts(&sandbox), 2);
}

/* A session that died can leave the VM reporting a mount nothing serves. */
#[test]
fn mounts_again_once_its_session_has_died() {
    let sandbox = fixture();
    touch(&sandbox, "vm.up");
    let _ = mount(&sandbox, &[]);
    let pid = sandbox
        .read("home/.local/state/avf/mounts/code/pid")
        .unwrap_or_default();
    let _ = Command::new("kill").arg(pid.trim()).status();
    let deadline = Instant::now() + Duration::from_secs(10);
    while alive(pid.trim()) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(100));
    }

    let _ = mount(&sandbox, &[]);

    assert_eq!(code_mounts(&sandbox), 2);
}

/* A mount unmounted lazily while busy keeps its session serving, which the
 * remount would otherwise leave running beside its own, with nothing
 * tracking it. */
#[test]
fn stops_the_recorded_session_before_mounting_again() {
    let sandbox = fixture();
    touch(&sandbox, "vm.up");
    let _ = mount(&sandbox, &[]);
    touch(&sandbox, "busy");
    let _ = std::fs::remove_file(mount_flag(&sandbox, &home(&sandbox, "code")));

    let _ = mount(&sandbox, &[]);

    let first = lines(&sandbox, "sshfs.pids")
        .first()
        .cloned()
        .unwrap_or_default();
    let deadline = Instant::now() + Duration::from_secs(10);
    while alive(&first) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(!alive(&first));
}

/* Android hands a dead session's pid to the next process, which then
 * answers for it though nothing is mounted. */
#[test]
fn mounts_over_a_recorded_pid_another_process_now_holds() {
    let sandbox = fixture();
    touch(&sandbox, "vm.up");
    let mut other = sandbox.spawning(|| Command::new("sleep").arg("30").spawn().unwrap());
    write(
        &sandbox,
        "home/.local/state/avf/mounts/code/pid",
        &format!("{}\n", other.id()),
    );

    let _ = mount(&sandbox, &[]);
    other.kill().unwrap();
    other.wait().unwrap();

    assert_eq!(code_mounts(&sandbox), 1);
}

#[test]
fn leaves_running_another_process_holding_the_recorded_pid() {
    let sandbox = fixture();
    touch(&sandbox, "vm.up");
    let mut other = sandbox.spawning(|| Command::new("sleep").arg("30").spawn().unwrap());
    write(
        &sandbox,
        "home/.local/state/avf/mounts/code/pid",
        &format!("{}\n", other.id()),
    );

    let _ = mount(&sandbox, &[]);
    let running = matches!(other.try_wait(), Ok(None));
    let _ = other.kill();
    let _ = other.wait();

    assert!(running);
}

/// Mounts with the ssh stub reporting a changed host key for each command
/// holding `command`, and whether that reached avf's stderr. ssh's stderr
/// carries what the ssh wrapper and ssh itself report.
fn shows_what_ssh_reports_for(command: &str) -> bool {
    let sandbox = fixture();
    touch(&sandbox, "vm.up");
    let said = "Host key verification failed.";

    let output = mount(
        &sandbox,
        &[("STUB_SSH_SAYS", said), ("STUB_SSH_SAYS_FOR", command)],
    );

    String::from_utf8_lossy(&output.stderr).contains(said)
}

#[test]
fn shows_what_ssh_reports_while_checking_the_mount() {
    assert!(shows_what_ssh_reports_for("mountpoint"));
}

#[test]
fn shows_what_ssh_reports_while_clearing_a_stale_mount() {
    assert!(shows_what_ssh_reports_for("fusermount3"));
}

/* A session whose pid can't be recorded is one no later run could find. */
#[test]
fn leaves_no_session_running_when_it_cannot_record_one() {
    let sandbox = fixture();
    touch(&sandbox, "vm.up");
    std::fs::create_dir_all(home(&sandbox, ".local/state/avf/mounts/code/pid")).unwrap();

    let _ = mount(&sandbox, &[]);
    std::thread::sleep(Duration::from_secs(1));

    let running: Vec<String> = lines(&sandbox, "sshfs.pids")
        .into_iter()
        .filter(|pid| alive(pid))
        .collect();
    assert_eq!(running, Vec::<String>::new());
}

#[test]
fn fails_when_sshfs_fails() {
    let sandbox = fixture();
    touch(&sandbox, "vm.up");

    let output = mount(&sandbox, &[("STUB_SSHFS_EXIT", "1")]);

    assert_ne!(output.status.code(), Some(0));
}

#[test]
fn gives_up_on_sshfs_without_waiting_out_the_timeout() {
    let sandbox = fixture();
    touch(&sandbox, "vm.up");
    let started = Instant::now();

    let _ = mount(&sandbox, &[("STUB_SSHFS_EXIT", "1")]);

    assert!(started.elapsed() < Duration::from_secs(MOUNT_TIMEOUT));
}

/* Left running, it could finish the mount later or hang, and the next run
 * would start another session beside it. */
#[test]
fn stops_its_session_when_the_mount_times_out() {
    let sandbox = fixture();
    touch(&sandbox, "vm.up");

    let _ = run_with(
        &sandbox,
        &["mount"],
        &[("AVF_MOUNT_TIMEOUT", "1"), ("STUB_SSHFS_DELAY", "10")],
    );

    let running: Vec<String> = lines(&sandbox, "sshfs.pids")
        .into_iter()
        .filter(|pid| alive(pid))
        .collect();
    assert_eq!(running, Vec::<String>::new());
}

#[test]
fn starts_the_vm_first() {
    let sandbox = fixture();

    let _ = mount(&sandbox, &[]);

    assert_eq!(
        lines(&sandbox, "am.log").first().map(String::as_str),
        Some(format!("start -n {TERMINAL_ACTIVITY}").as_str())
    );
}
