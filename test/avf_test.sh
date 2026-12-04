#!/usr/bin/env bash
#
# Tests for avf (home/dot_local/bin/executable_avf), which drives the Debian
# VM of Android's Terminal app from Termux.
#
# `bootstrap` puts a one-time setup command on the clipboard for the user to
# paste into the VM, so these tests capture what the clipboard stub received
# and then run that command in a sandbox. Inside it, `sudo` is a stub that
# records each privileged call, and the stdin it was handed, instead of running
# it; everything unprivileged runs for real against the sandbox HOME.
#
# `up` launches the Terminal app through `am` and probes sshd with
# `ssh-keyscan`. Both are stubs that share a little state: the `am` stub marks
# the VM as booting, and the `ssh-keyscan` stub answers once a set number of
# probes has passed since then, so a test can stage a VM that is already up,
# boots after a delay, or never comes up.
#
# `provision` sends a script to the VM over `ssh avf`. The `ssh` stub on PATH
# runs the remote command in the same sandbox `bootstrap`'s command runs in,
# so the gate that decides whether to provision works on real files.
#
# `mount` pipes Termux's `sftp-server` into `ssh avf sshfs` and leaves the
# pair running in the background. The `sftp-server` stub echoes, and the
# `sshfs` stub marks the directory it mounts and then holds the pipeline open
# for as long as that mark exists, so removing it is how a test ends a mount,
# and tearDown's removal of the sandbox ends any mount a test left running.
# Each directory has a mark of its own (see mount_flag), so one mount coming up
# says nothing about another.
#
# The script reaches Termux only through TERMUX__PREFIX, PATH and HOME, so each
# test points them at a sandbox. It is run with `bash` rather than through its
# shebang, which names Termux's bash and exists nowhere else.
#
#   mise run test:shunit2 [-- shUnit2 args, e.g. a test_* name filter]
#
# Built on the vendored shUnit2 (vendor/shunit2): each behavior is a `test_*`
# function, discovered and summarized by the framework. Deliberately no `set -e`
# -- errexit fights shUnit2.

cd "$(dirname "$0")/.." || exit 1

readonly ROOT="$PWD"
readonly SCRIPT="$ROOT/home/dot_local/bin/executable_avf"

readonly PUBKEY='ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIStubStubStubStubStubStubStubStubStubStub primary'

# --- harness ----------------------------------------------------------------

# Builds a sandbox and prints its path. It holds:
#   prefix/bin/ssh       answers `-G avf` with hostname $STUB_SSH_HOST
#                        (default localhost) and port $STUB_SSH_PORT
#                        (default 2222); appends the operation of `-O <op>
#                        avf` to control.log, and succeeds if master.up
#                        exists, which `stop` removes
#   prefix/bin/am        appends its argv to am.log and exits $STUB_AM_EXIT;
#                        starting the Terminal app creates vm.booting
#   prefix/bin/ssh-keyscan
#                        appends its argv to keyscan.log; succeeds if vm.up
#                        exists, or on the $STUB_BOOT_PROBES-th probe
#                        (default 1) after vm.booting appeared
#   prefix/libexec/sftp-server
#                        appends its argv to sftp-server.log, then copies stdin
#                        to stdout
#   bin/setsid           runs its arguments, as macOS has no setsid
#   bin/ssh              runs the command given after `avf` with bash, as
#                        the VM would, with HOME at vmhome
#   bin/termux-clipboard-set
#                        saves stdin to clipboard.txt; exits $STUB_CLIP_EXIT
#   vmbin/fusermount3    appends its argv to fusermount.log
#   vmbin/mountpoint     succeeds if the mark for its directory exists
#   vmbin/sshfs          appends its argv to sshfs.log; exits $STUB_SSHFS_EXIT
#                        if set, or else creates its directory's mark after
#                        $STUB_SSHFS_DELAY seconds and runs while it exists
#   vmbin/sudo           appends its argv to sudo.log; runs `tee` and `grep`
#                        with every /etc path moved under root/, and only
#                        logs the rest, exiting $STUB_SUDO_EXIT
#   home/.ssh/primary.pub
make_sandbox() {
  local sandbox
  sandbox=$(mktemp -d)
  mkdir -p "$sandbox/prefix/bin" "$sandbox/prefix/libexec" "$sandbox/bin" \
    "$sandbox/vmbin" "$sandbox/home/.ssh" "$sandbox/vmhome"

  cat >"$sandbox/prefix/bin/ssh" <<STUB
#!$(command -v sh)
for arg; do
  [ "\${prev:-}" = -O ] && op=\$arg
  prev=\$arg last=\$arg
done
if [ -n "\${op:-}" ]; then
  printf '%s\n' "\$op" >>"$sandbox/control.log"
  [ "\$last" = avf ] && [ -e "$sandbox/master.up" ] || exit 255
  [ "\$op" = stop ] && rm "$sandbox/master.up"
  exit 0
fi
case " \$* " in *' -G '*) [ "\$last" = avf ] || exit 255 ;; *) exit 255 ;; esac
# Real ssh warns about the tty it will not get even under -G, unless -T.
case " \$* " in *' -T '*) ;; *)
  echo 'Pseudo-terminal will not be allocated because stdin is not a terminal.' >&2
  ;;
esac
printf 'user droid\nhostname %s\nport %s\n' \
  "\${STUB_SSH_HOST:-localhost}" "\${STUB_SSH_PORT:-2222}"
STUB

  cat >"$sandbox/prefix/bin/am" <<STUB
#!$(command -v sh)
printf '%s\n' "\$*" >>"$sandbox/am.log"
[ "\${STUB_AM_EXIT:-0}" -eq 0 ] || exit "\$STUB_AM_EXIT"
case "\$*" in
  *com.android.virtualization.terminal/*) touch "$sandbox/vm.booting" ;;
esac
STUB

  cat >"$sandbox/prefix/bin/ssh-keyscan" <<STUB
#!$(command -v sh)
printf '%s\n' "\$*" >>"$sandbox/keyscan.log"
[ -e "$sandbox/vm.up" ] && exit 0
[ -e "$sandbox/vm.booting" ] || exit 1
echo probe >>"$sandbox/vm.booting"
[ "\$(wc -l <"$sandbox/vm.booting")" -ge "\${STUB_BOOT_PROBES:-1}" ]
STUB

  cat >"$sandbox/bin/ssh" <<STUB
#!$(command -v sh)
for arg; do
  shift
  [ "\$arg" = avf ] || continue
  HOME="$sandbox/vmhome" PATH="$sandbox/vmbin:\$PATH" exec bash -c "\$*"
done
exit 255
STUB

  cat >"$sandbox/bin/termux-clipboard-set" <<STUB
#!$(command -v sh)
cat >"$sandbox/clipboard.txt"
exit "\${STUB_CLIP_EXIT:-0}"
STUB

  cat >"$sandbox/vmbin/sudo" <<STUB
#!$(command -v sh)
printf '%s\n' "\$*" >>"$sandbox/sudo.log"
case "\$1" in tee | grep) ;; *) exit "\${STUB_SUDO_EXIT:-0}" ;; esac
cmd=\$1
shift
for arg; do
  shift
  case "\$arg" in
    /etc/*) arg=$sandbox/root\$arg && mkdir -p "\${arg%/*}" ;;
  esac
  set -- "\$@" "\$arg"
done
exec "\$cmd" "\$@"
STUB

  cat >"$sandbox/prefix/libexec/sftp-server" <<STUB
#!$(command -v sh)
printf '%s\n' "\$*" >>"$sandbox/sftp-server.log"
exec cat
STUB

  cat >"$sandbox/bin/setsid" <<STUB
#!$(command -v sh)
exec "\$@"
STUB

  cat >"$sandbox/vmbin/fusermount3" <<STUB
#!$(command -v sh)
printf '%s\n' "\$*" >>"$sandbox/fusermount.log"
STUB

  cat >"$sandbox/vmbin/mountpoint" <<STUB
#!$(command -v sh)
for dir; do :; done
[ -e "$sandbox/mounted\$(printf %s "\$dir" | tr / _)" ]
STUB

  cat >"$sandbox/vmbin/sshfs" <<STUB
#!$(command -v sh)
printf '%s\n' "\$*" >>"$sandbox/sshfs.log"
[ -z "\${STUB_SSHFS_EXIT:-}" ] || exit "\$STUB_SSHFS_EXIT"
sleep "\${STUB_SSHFS_DELAY:-0}"
for dir; do :; done
flag="$sandbox/mounted\$(printf %s "\$dir" | tr / _)"
touch "\$flag"
while [ -e "\$flag" ]; do sleep 0.1; done
STUB

  chmod +x "$sandbox/prefix/bin/ssh" "$sandbox/prefix/bin/am" \
    "$sandbox/prefix/bin/ssh-keyscan" "$sandbox/prefix/libexec/sftp-server" \
    "$sandbox/bin/setsid" "$sandbox/bin/ssh" \
    "$sandbox/bin/termux-clipboard-set" "$sandbox/vmbin/fusermount3" \
    "$sandbox/vmbin/mountpoint" "$sandbox/vmbin/sshfs" "$sandbox/vmbin/sudo"
  printf '%s\n' "$PUBKEY" >"$sandbox/home/.ssh/primary.pub"
  printf '%s\n' "$sandbox"
}

run_script() {
  TERMUX__PREFIX="$SANDBOX/prefix" HOME="$SANDBOX/home" \
    PATH="$SANDBOX/bin:$PATH" bash "$SCRIPT" "$@"
}

# Runs the command bootstrap copied as the VM would, with its own HOME.
run_in_vm() {
  HOME="$SANDBOX/vmhome" PATH="$SANDBOX/vmbin:$PATH" \
    bash -c "$(cat "$SANDBOX/clipboard.txt")"
}

setUp() {
  SANDBOX=$(make_sandbox)
}

tearDown() {
  rm -rf "$SANDBOX"
}

# --- tests: bootstrap -------------------------------------------------------

test_bootstrap_command_authorizes_the_primary_key() {
  run_script bootstrap 2>/dev/null
  run_in_vm

  assertEquals "$PUBKEY" "$(cat "$SANDBOX/vmhome/.ssh/authorized_keys" 2>/dev/null)"
}

test_bootstrap_command_authorizes_the_key_once_when_rerun() {
  run_script bootstrap 2>/dev/null
  run_in_vm
  run_in_vm

  assertEquals 1 "$(grep -cxF "$PUBKEY" "$SANDBOX/vmhome/.ssh/authorized_keys" 2>/dev/null)"
}

# Matches the exact octal mode with `find -perm`, which GNU and BSD both
# accept, where `stat` takes different flags on each.
has_mode() { # $1 = path, $2 = octal mode
  [ -n "$(find "$1" -prune -perm "$2" 2>/dev/null)" ]
}

test_bootstrap_command_restricts_the_ssh_directory_to_its_owner() {
  # Git Bash on NTFS accepts chmod and changes nothing, so there is no mode
  # to assert.
  mkdir "$SANDBOX/probe" && chmod 700 "$SANDBOX/probe"
  has_mode "$SANDBOX/probe" 700 || startSkipping

  run_script bootstrap 2>/dev/null
  run_in_vm

  assertTrue 'mode is not 700' "has_mode '$SANDBOX/vmhome/.ssh' 700"
}

test_bootstrap_command_installs_openssh_server() {
  run_script bootstrap 2>/dev/null
  run_in_vm

  assertContains "$(cat "$SANDBOX/sudo.log" 2>/dev/null)" \
    'apt-get install -y openssh-server'
}

test_bootstrap_command_listens_on_the_port_the_ssh_config_names() {
  STUB_SSH_PORT=2345 run_script bootstrap 2>/dev/null
  run_in_vm

  assertContains \
    "$(cat "$SANDBOX/root/etc/ssh/sshd_config.d/avf.conf" 2>/dev/null)" \
    'Port 2345'
}

test_bootstrap_command_disables_password_logins() {
  run_script bootstrap 2>/dev/null
  run_in_vm

  assertContains \
    "$(cat "$SANDBOX/root/etc/ssh/sshd_config.d/avf.conf" 2>/dev/null)" \
    'PasswordAuthentication no'
}

test_bootstrap_command_restarts_sshd_after_configuring_it() {
  run_script bootstrap 2>/dev/null
  run_in_vm

  assertEquals 'systemctl restart ssh' \
    "$(tail -n 1 "$SANDBOX/sudo.log" 2>/dev/null)"
}

test_bootstrap_prints_the_command_when_the_clipboard_fails() {
  local printed
  printed=$(STUB_CLIP_EXIT=1 run_script bootstrap 2>/dev/null)

  assertEquals "$(cat "$SANDBOX/clipboard.txt")" "$printed"
}

test_bootstrap_fails_without_the_primary_public_key() {
  rm "$SANDBOX/home/.ssh/primary.pub"

  run_script bootstrap 2>/dev/null
  assertNotEquals 0 "$?"
}

# --- tests: up --------------------------------------------------------------

readonly TERMINAL_ACTIVITY='com.android.virtualization.terminal/.new2.ui.MainActivity'
readonly TERMUX_ACTIVITY='com.termux/.app.TermuxActivity'

test_up_leaves_a_running_vm_alone() {
  touch "$SANDBOX/vm.up"

  run_script up 2>/dev/null

  assertFalse 'am was called' "[ -e '$SANDBOX/am.log' ]"
}

test_up_is_silent_when_the_vm_is_running() {
  touch "$SANDBOX/vm.up"

  assertEquals '' "$(run_script up 2>&1)"
}

# An open shared connection is one the VM's sshd is still serving.
test_up_skips_the_probe_while_a_shared_connection_is_open() {
  touch "$SANDBOX/master.up"

  run_script up 2>/dev/null

  assertFalse 'probed anyway' "[ -e '$SANDBOX/keyscan.log' ]"
}

test_up_launches_the_terminal_app_when_the_vm_is_down() {
  run_script up 2>/dev/null

  assertEquals "start -n $TERMINAL_ACTIVITY" \
    "$(head -n 1 "$SANDBOX/am.log" 2>/dev/null)"
}

test_up_waits_for_sshd_to_answer() {
  STUB_BOOT_PROBES=3 run_script up 2>/dev/null
  assertEquals 0 "$?"
}

test_up_returns_to_termux_once_sshd_answers() {
  run_script up 2>/dev/null

  assertEquals "start -n $TERMUX_ACTIVITY" \
    "$(tail -n 1 "$SANDBOX/am.log" 2>/dev/null)"
}

test_up_probes_the_endpoint_the_ssh_config_names() {
  touch "$SANDBOX/vm.up"

  STUB_SSH_HOST=vm.test STUB_SSH_PORT=2345 run_script up 2>/dev/null

  assertEquals '-T 2 -p 2345 vm.test' \
    "$(head -n 1 "$SANDBOX/keyscan.log" 2>/dev/null)"
}

test_up_fails_when_sshd_never_answers() {
  AVF_UP_TIMEOUT=1 STUB_BOOT_PROBES=1000 run_script up 2>/dev/null
  assertNotEquals 0 "$?"
}

# The Terminal app stays in front so whatever held the VM up, such as a
# permission prompt, is on screen.
test_up_leaves_the_terminal_app_in_front_when_sshd_never_answers() {
  AVF_UP_TIMEOUT=1 STUB_BOOT_PROBES=1000 run_script up 2>/dev/null

  assertNotContains "$(cat "$SANDBOX/am.log" 2>/dev/null)" "$TERMUX_ACTIVITY"
}

test_up_fails_when_the_terminal_app_cannot_be_launched() {
  AVF_UP_TIMEOUT=1 STUB_AM_EXIT=2 run_script up 2>/dev/null
  assertNotEquals 0 "$?"
}

# An activity Android cannot resolve, as after an app update renames it, will
# never boot the VM, so there is nothing to wait for.
test_up_stops_probing_when_the_terminal_app_cannot_be_launched() {
  AVF_UP_TIMEOUT=5 STUB_AM_EXIT=2 run_script up 2>/dev/null

  assertEquals 1 "$(wc -l <"$SANDBOX/keyscan.log" 2>/dev/null | tr -d ' ')"
}

# --- tests: provision -------------------------------------------------------

# Where the VM keeps the copy of the script it last ran to completion.
readonly PROVISIONED='vmhome/.local/state/avf/provision.sh'

# Prints each word of every `apt-get install` call after the subcommand, one
# per line: its options and its packages.
install_args() {
  sed -n 's/^apt-get install //p' "$SANDBOX/sudo.log" 2>/dev/null | tr ' ' '\n'
}

installs() { # $1 = package
  install_args | grep -qxF -e "$1"
}

test_provision_installs_docker() {
  touch "$SANDBOX/vm.up"

  run_script provision 2>/dev/null

  assertTrue 'docker.io not installed' 'installs docker.io'
}

# Debian's docker.io only recommends its CLI.
test_provision_installs_the_docker_cli() {
  touch "$SANDBOX/vm.up"

  run_script provision 2>/dev/null

  assertTrue 'docker-cli not installed' 'installs docker-cli'
}

# The Docker daemon verifies registries against the system's CA store.
test_provision_installs_ca_certificates() {
  touch "$SANDBOX/vm.up"

  run_script provision 2>/dev/null

  assertTrue 'ca-certificates not installed' 'installs ca-certificates'
}

test_provision_leaves_out_recommended_packages() {
  touch "$SANDBOX/vm.up"

  run_script provision 2>/dev/null

  assertTrue 'recommends installed' 'installs --no-install-recommends'
}

test_provision_installs_docker_compose() {
  touch "$SANDBOX/vm.up"

  run_script provision 2>/dev/null

  assertTrue 'docker-compose not installed' 'installs docker-compose'
}

test_provision_installs_docker_buildx() {
  touch "$SANDBOX/vm.up"

  run_script provision 2>/dev/null

  assertTrue 'docker-buildx not installed' 'installs docker-buildx'
}

test_provision_installs_sshfs() {
  touch "$SANDBOX/vm.up"

  run_script provision 2>/dev/null

  assertTrue 'sshfs not installed' 'installs sshfs'
}

# Debian's fuse3 ships the option commented out.
stage_fuse_conf() {
  mkdir -p "$SANDBOX/root/etc"
  printf '#mount_max = 1000\n#user_allow_other\n' >"$SANDBOX/root/etc/fuse.conf"
}

test_provision_lets_fuse_mounts_allow_other_users() {
  touch "$SANDBOX/vm.up"
  stage_fuse_conf

  run_script provision 2>/dev/null

  assertEquals 1 "$(grep -cx user_allow_other "$SANDBOX/root/etc/fuse.conf")"
}

test_provision_allows_other_users_once_when_rerun() {
  touch "$SANDBOX/vm.up"
  stage_fuse_conf
  run_script provision 2>/dev/null
  echo stale >"$SANDBOX/$PROVISIONED"

  run_script provision 2>/dev/null

  assertEquals 1 "$(grep -cx user_allow_other "$SANDBOX/root/etc/fuse.conf")"
}

test_provision_adds_the_user_to_the_docker_group() {
  touch "$SANDBOX/vm.up"

  run_script provision 2>/dev/null

  assertContains "$(cat "$SANDBOX/sudo.log" 2>/dev/null)" \
    "usermod -aG docker $(id -un)"
}

test_provision_disables_the_cri_plugin_of_containerd() {
  touch "$SANDBOX/vm.up"

  run_script provision 2>/dev/null

  assertContains "$(cat "$SANDBOX/root/etc/containerd/avf.toml" 2>/dev/null)" \
    'disabled_plugins = ["io.containerd.grpc.v1.cri"]'
}

test_provision_starts_containerd_with_its_own_config() {
  touch "$SANDBOX/vm.up"

  run_script provision 2>/dev/null

  assertContains \
    "$(cat "$SANDBOX/root/etc/systemd/system/containerd.service.d/avf.conf" 2>/dev/null)" \
    'ExecStart=/usr/bin/containerd --config /etc/containerd/avf.toml'
}

# Line number of the first sudo call matching $1, or nothing.
sudo_line() {
  grep -nxF "$1" "$SANDBOX/sudo.log" 2>/dev/null | head -n 1 | cut -d: -f1
}

test_provision_restarts_containerd_on_its_reloaded_unit() {
  touch "$SANDBOX/vm.up"

  run_script provision 2>/dev/null

  local reload restart
  reload=$(sudo_line 'systemctl daemon-reload')
  restart=$(sudo_line 'systemctl restart containerd')
  assertTrue "reload at '$reload', restart at '$restart'" \
    "[ -n '$reload' ] && [ -n '$restart' ] && [ '$reload' -lt '$restart' ]"
}

# A shared connection keeps the groups it logged in with, so one opened before
# the docker group was granted would refuse docker until it expired.
test_provision_stops_the_shared_connection_last() {
  touch "$SANDBOX/vm.up" "$SANDBOX/master.up"

  run_script provision 2>/dev/null

  assertEquals stop "$(tail -n 1 "$SANDBOX/control.log" 2>/dev/null)"
}

test_provision_succeeds_without_a_shared_connection() {
  touch "$SANDBOX/vm.up"

  run_script provision 2>/dev/null
  assertEquals 0 "$?"
}

test_provision_skips_a_vm_provisioned_by_the_same_script() {
  touch "$SANDBOX/vm.up"
  run_script provision 2>/dev/null
  rm -f "$SANDBOX/sudo.log"

  run_script provision 2>/dev/null

  assertFalse 'provisioned again' "[ -e '$SANDBOX/sudo.log' ]"
}

test_provision_reruns_when_the_script_has_changed() {
  touch "$SANDBOX/vm.up"
  run_script provision 2>/dev/null
  echo stale >"$SANDBOX/$PROVISIONED"
  rm -f "$SANDBOX/sudo.log"

  run_script provision 2>/dev/null

  assertTrue 'not provisioned again' 'installs docker.io'
}

test_provision_fails_when_a_step_fails() {
  touch "$SANDBOX/vm.up"

  STUB_SUDO_EXIT=1 run_script provision 2>/dev/null
  assertNotEquals 0 "$?"
}

test_provision_retries_after_a_failed_run() {
  touch "$SANDBOX/vm.up"
  STUB_SUDO_EXIT=1 run_script provision 2>/dev/null
  rm -f "$SANDBOX/sudo.log"

  run_script provision 2>/dev/null

  assertTrue 'not retried' 'installs docker.io'
}

test_provision_starts_the_vm_first() {
  run_script provision 2>/dev/null

  assertEquals "start -n $TERMINAL_ACTIVITY" \
    "$(head -n 1 "$SANDBOX/am.log" 2>/dev/null)"
}

test_provision_stops_when_the_vm_does_not_come_up() {
  AVF_UP_TIMEOUT=1 STUB_BOOT_PROBES=1000 run_script provision 2>/dev/null

  assertFalse 'provisioned anyway' "[ -e '$SANDBOX/sudo.log' ]"
}

# --- tests: mount -----------------------------------------------------------

readonly MOUNT_TIMEOUT=5

run_mount() {
  AVF_MOUNT_TIMEOUT=$MOUNT_TIMEOUT run_script mount 2>/dev/null
}

# Prints the mark the sshfs stub keeps for a directory while it is mounted.
mount_flag() { # $1 = directory
  printf '%s/mounted%s\n' "$SANDBOX" "$(printf %s "$1" | tr / _)"
}

# Prints how many times sshfs was started for ~/code.
code_mounts() {
  grep -c -- ":$SANDBOX/home/code " "$SANDBOX/sshfs.log" 2>/dev/null
}

test_mount_mounts_code_at_the_same_path_in_the_vm() {
  touch "$SANDBOX/vm.up"

  run_mount

  assertContains "$(cat "$SANDBOX/sshfs.log" 2>/dev/null)" \
    ":$SANDBOX/home/code $SANDBOX/home/code"
}

# The VM has already applied the creating process's umask by the time a mode
# reaches sftp-server, so a mask of the server's own, inherited from Termux,
# would narrow it a second time.
test_mount_has_sftp_server_apply_no_umask_of_its_own() {
  touch "$SANDBOX/vm.up"

  run_mount

  assertContains "$(cat "$SANDBOX/sftp-server.log" 2>/dev/null)" '-u 000'
}

# agentbox's Compose stack bind-mounts its secrets from this path, with no
# fallback when the VM cannot resolve it.
test_mount_mounts_the_agentbox_secrets_at_the_same_path_in_the_vm() {
  touch "$SANDBOX/vm.up"

  run_mount

  local dir=$SANDBOX/home/.config/agent-sandbox/secrets
  assertContains "$(cat "$SANDBOX/sshfs.log" 2>/dev/null)" ":$dir $dir"
}

# sshfs cannot mount a path that Termux does not have.
test_mount_creates_the_agentbox_secrets_dir_in_termux() {
  touch "$SANDBOX/vm.up"

  run_mount

  assertTrue 'no secrets dir' \
    "[ -d '$SANDBOX/home/.config/agent-sandbox/secrets' ]"
}

test_mount_creates_the_agentbox_secrets_dir_readable_by_its_owner_alone() {
  # Git Bash on NTFS accepts chmod and changes nothing, so there is no mode
  # to assert.
  mkdir "$SANDBOX/probe" && chmod 700 "$SANDBOX/probe"
  has_mode "$SANDBOX/probe" 700 || startSkipping
  touch "$SANDBOX/vm.up"

  (umask 022 && run_mount)

  assertTrue 'mode is not 700' \
    "has_mode '$SANDBOX/home/.config/agent-sandbox/secrets' 700"
}

# The Docker daemon that bind-mounts from it runs as root.
test_mount_lets_other_users_through() {
  touch "$SANDBOX/vm.up"

  run_mount

  assertContains "$(cat "$SANDBOX/sshfs.log" 2>/dev/null)" 'allow_other'
}

test_mount_gives_the_user_the_mountpoint() {
  touch "$SANDBOX/vm.up"

  run_mount

  assertContains "$(cat "$SANDBOX/sudo.log" 2>/dev/null)" \
    "install -d -o $(id -un) $SANDBOX/home/code"
}

# A session that died leaves its mount behind, which refuses every access
# until it is unmounted.
test_mount_clears_a_mount_left_by_a_dead_session() {
  touch "$SANDBOX/vm.up"

  run_mount

  assertContains "$(cat "$SANDBOX/fusermount.log" 2>/dev/null)" \
    "-uz $SANDBOX/home/code"
}

# Docker would otherwise bind the empty mountpoint.
test_mount_waits_until_the_vm_has_mounted() {
  touch "$SANDBOX/vm.up"

  STUB_SSHFS_DELAY=1 run_mount

  assertTrue 'returned before the mount' "[ -e '$(mount_flag "$SANDBOX/home/code")' ]"
}

test_mount_leaves_a_live_mount_alone() {
  touch "$SANDBOX/vm.up"
  run_mount

  run_mount

  assertEquals 1 "$(code_mounts)"
}

# Ends the mount and waits, up to 10s, for the session `mount` recorded to
# exit, since the stub returning does not mean that process is gone yet.
end_mount() {
  local pid
  pid=$(cat "$SANDBOX/home/.local/state/avf/mounts/code/pid")
  rm "$(mount_flag "$SANDBOX/home/code")"
  local tries=100
  while kill -0 "$pid" 2>/dev/null && ((tries-- > 0)); do sleep 0.1; done
}

test_mount_mounts_again_once_the_mount_has_ended() {
  touch "$SANDBOX/vm.up"
  run_mount
  end_mount

  run_mount

  assertEquals 2 "$(code_mounts)"
}

test_mount_fails_when_sshfs_fails() {
  touch "$SANDBOX/vm.up"

  STUB_SSHFS_EXIT=1 run_mount
  assertNotEquals 0 "$?"
}

test_mount_gives_up_on_sshfs_without_waiting_out_the_timeout() {
  touch "$SANDBOX/vm.up"

  local start=$SECONDS
  STUB_SSHFS_EXIT=1 run_mount

  assertTrue "took $((SECONDS - start))s" "[ $((SECONDS - start)) -lt $MOUNT_TIMEOUT ]"
}

test_mount_starts_the_vm_first() {
  run_mount

  assertEquals "start -n $TERMINAL_ACTIVITY" \
    "$(head -n 1 "$SANDBOX/am.log" 2>/dev/null)"
}

# --- tests: usage -----------------------------------------------------------

test_rejects_an_unknown_subcommand() {
  run_script frobnicate 2>/dev/null
  assertEquals 2 "$?"
}

# shUnit2 takes over here: it discovers the test_* functions above and prints
# the run summary.
# shellcheck source=/dev/null
. ./vendor/shunit2
