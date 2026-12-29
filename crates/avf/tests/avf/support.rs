//! The sandbox the tests run avf in, standing in for Termux and the VM.

use gtbuchanan_test_utils::Sandbox;
use std::ffi::OsStr;
use std::path::PathBuf;
use std::process::{Command, Output};

pub const PUBKEY: &str =
    "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIStubStubStubStubStubStubStubStubStubStub primary";
pub const TERMINAL_ACTIVITY: &str = "com.android.virtualization.terminal/.new2.ui.MainActivity";

/// A sandbox holding:
/// - `prefix/bin/ssh`, which answers `-G avf` with hostname `$STUB_SSH_HOST`
///   (default localhost) and port `$STUB_SSH_PORT` (default 2222), appends
///   the operation of `-O <op> avf` to control.log, and succeeds if
///   master.up exists, which `stop` removes;
/// - `prefix/bin/am`, which appends its arguments to am.log and exits
///   `$STUB_AM_EXIT`, or prints `$STUB_AM_SAYS` and exits 0; starting the
///   Terminal app creates vm.booting;
/// - `prefix/bin/ssh-keyscan`, which appends its arguments to keyscan.log
///   and succeeds if vm.up exists, or on the `$STUB_BOOT_PROBES`-th probe
///   (default 1) after vm.booting appeared;
/// - `prefix/libexec/sftp-server`, which appends its arguments to
///   sftp-server.log, then copies stdin to stdout;
/// - `bin/setsid`, which runs its arguments, as macOS has no setsid;
/// - `bin/ssh`, which prints `$STUB_SSH_SAYS` on stderr for a command holding
///   `$STUB_SSH_SAYS_FOR`, and exits 255, as ssh does when it can't reach the
///   VM, for one holding `$STUB_SSH_FAILS_FOR`; it otherwise runs the command
///   given after `avf` with bash, as the VM would, with HOME at vmhome;
/// - `bin/termux-clipboard-set`, which saves stdin to clipboard.txt and exits
///   `$STUB_CLIP_EXIT`;
/// - `vmbin/fusermount3`, which appends its arguments to fusermount.log and
///   unmounts its directory by removing its mark;
/// - `vmbin/mountpoint`, which succeeds if the mark for its directory exists;
/// - `vmbin/sshfs`, which appends its arguments to sshfs.log and its pid to
///   sshfs.pids, and exits
///   `$STUB_SSHFS_EXIT` if set, or else creates its directory's mark after
///   `$STUB_SSHFS_DELAY` seconds and runs while it exists, or while busy
///   exists, as a lazily unmounted mount serves until nothing is using it;
/// - `vmbin/sudo`, which appends its arguments to sudo.log, runs `tee` and
///   `grep` with every /etc path moved under root/, and only logs the rest;
/// - `home/.ssh/primary.pub`;
/// - `home/.local/lib/avf-provision.sh`, which appends to provision.log and
///   exits `$STUB_PROVISION_EXIT`.
pub fn fixture() -> Sandbox {
    let sandbox = Sandbox::new();
    sandbox.stub(
        "prefix/bin/ssh",
        r#"for arg; do
  [ "${prev:-}" = -O ] && op=$arg
  prev=$arg last=$arg
done
if [ -n "${op:-}" ]; then
  printf '%s\n' "$op" >>"$SANDBOX/control.log"
  [ "$last" = avf ] && [ -e "$SANDBOX/master.up" ] || exit 255
  [ "$op" = stop ] && rm "$SANDBOX/master.up"
  exit 0
fi
case " $* " in *' -G '*) [ "$last" = avf ] || exit 255 ;; *) exit 255 ;; esac
printf 'user droid\nhostname %s\nport %s\n' "${STUB_SSH_HOST:-localhost}" "${STUB_SSH_PORT:-2222}"
"#,
    );
    sandbox.stub(
        "prefix/bin/am",
        r#"printf '%s\n' "$*" >>"$SANDBOX/am.log"
[ "${STUB_AM_EXIT:-0}" -eq 0 ] || exit "$STUB_AM_EXIT"
[ -z "${STUB_AM_SAYS:-}" ] || { printf '%s\n' "$STUB_AM_SAYS"; exit 0; }
case "$*" in *com.android.virtualization.terminal/*) touch "$SANDBOX/vm.booting" ;; esac
"#,
    );
    sandbox.stub(
        "prefix/bin/ssh-keyscan",
        r#"printf '%s\n' "$*" >>"$SANDBOX/keyscan.log"
[ -e "$SANDBOX/vm.up" ] && exit 0
[ -e "$SANDBOX/vm.booting" ] || exit 1
echo probe >>"$SANDBOX/vm.booting"
[ "$(wc -l <"$SANDBOX/vm.booting")" -ge "${STUB_BOOT_PROBES:-1}" ]
"#,
    );
    sandbox.stub(
        "prefix/libexec/sftp-server",
        r#"printf '%s\n' "$*" >>"$SANDBOX/sftp-server.log"
exec cat
"#,
    );
    sandbox.stub("bin/setsid", r#"exec "$@""#);
    sandbox.stub(
        "bin/ssh",
        r#"case "$*" in *"${STUB_SSH_SAYS_FOR:-}"*)
  [ -z "${STUB_SSH_SAYS:-}" ] || printf '%s\n' "$STUB_SSH_SAYS" >&2 ;;
esac
case "$*" in *"${STUB_SSH_FAILS_FOR:-}"*)
  [ -z "${STUB_SSH_FAILS_FOR:-}" ] || exit 255 ;;
esac
for arg; do
  shift
  [ "$arg" = avf ] || continue
  HOME="$SANDBOX/vmhome" PATH="$SANDBOX/vmbin:$PATH" exec bash -c "$*"
done
exit 255
"#,
    );
    sandbox.stub(
        "bin/termux-clipboard-set",
        r#"cat >"$SANDBOX/clipboard.txt"
exit "${STUB_CLIP_EXIT:-0}"
"#,
    );
    sandbox.stub(
        "vmbin/fusermount3",
        r#"printf '%s\n' "$*" >>"$SANDBOX/fusermount.log"
for dir; do :; done
rm -f "$SANDBOX/mounted$(printf %s "$dir" | tr / _)"
"#,
    );
    sandbox.stub(
        "vmbin/mountpoint",
        r#"for dir; do :; done
[ -e "$SANDBOX/mounted$(printf %s "$dir" | tr / _)" ]
"#,
    );
    sandbox.stub(
        "vmbin/sshfs",
        r#"printf '%s\n' "$*" >>"$SANDBOX/sshfs.log"
echo "$$" >>"$SANDBOX/sshfs.pids"
[ -z "${STUB_SSHFS_EXIT:-}" ] || exit "$STUB_SSHFS_EXIT"
sleep "${STUB_SSHFS_DELAY:-0}"
for dir; do :; done
flag="$SANDBOX/mounted$(printf %s "$dir" | tr / _)"
touch "$flag"
while [ -e "$flag" ] || [ -e "$SANDBOX/busy" ]; do sleep 0.1; done
"#,
    );
    sandbox.stub(
        "vmbin/sudo",
        r#"printf '%s\n' "$*" >>"$SANDBOX/sudo.log"
case "$1" in tee | grep) ;; *) exit 0 ;; esac
cmd=$1
shift
for arg; do
  shift
  case "$arg" in
    /etc/*) arg=$SANDBOX/root$arg && mkdir -p "${arg%/*}" ;;
  esac
  set -- "$@" "$arg"
done
exec "$cmd" "$@"
"#,
    );
    sandbox.stub(
        "home/.local/lib/avf-provision.sh",
        r#"echo ran >>"$SANDBOX/provision.log"
exit "${STUB_PROVISION_EXIT:-0}"
"#,
    );
    std::fs::create_dir_all(sandbox.root().join("vmhome")).unwrap();
    write(&sandbox, "home/.ssh/primary.pub", &format!("{PUBKEY}\n"));
    sandbox
}

pub fn write(sandbox: &Sandbox, relative: &str, contents: &str) {
    let path = sandbox.root().join(relative);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, contents).unwrap();
}

pub fn touch(sandbox: &Sandbox, relative: &str) {
    write(sandbox, relative, "");
}

fn avf<S: AsRef<OsStr>>(sandbox: &Sandbox, args: &[S]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_avf"));
    command
        .args(args)
        .env_remove("AVF_UP_TIMEOUT")
        .env_remove("AVF_MOUNT_TIMEOUT")
        .env("TERMUX__PREFIX", sandbox.root().join("prefix"))
        .env("HOME", sandbox.root().join("home"))
        .env("PATH", sandbox.path_with("bin"));
    command
}

pub fn run<S: AsRef<OsStr>>(sandbox: &Sandbox, args: &[S]) -> Output {
    sandbox.output(&mut avf(sandbox, args))
}

/// A VM whose sshd never answers, with `up` giving up on it at once.
pub const VM_NEVER_BOOTS: &[(&str, &str)] =
    &[("AVF_UP_TIMEOUT", "1"), ("STUB_BOOT_PROBES", "1000")];

/// Runs avf with `args`, and `envs` set on top of the sandbox's environment.
pub fn run_with(sandbox: &Sandbox, args: &[&str], envs: &[(&str, &str)]) -> Output {
    sandbox.output(avf(sandbox, args).envs(envs.iter().copied()))
}

pub fn lines(sandbox: &Sandbox, relative: &str) -> Vec<String> {
    sandbox
        .read(relative)
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

pub fn home(sandbox: &Sandbox, relative: &str) -> PathBuf {
    sandbox.root().join("home").join(relative)
}
