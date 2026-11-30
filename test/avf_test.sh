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
#                        (default 2222)
#   prefix/bin/am        appends its argv to am.log and exits $STUB_AM_EXIT;
#                        starting the Terminal app creates vm.booting
#   prefix/bin/ssh-keyscan
#                        appends its argv to keyscan.log; succeeds if vm.up
#                        exists, or on the $STUB_BOOT_PROBES-th probe
#                        (default 1) after vm.booting appeared
#   bin/termux-clipboard-set
#                        saves stdin to clipboard.txt; exits $STUB_CLIP_EXIT
#   vmbin/sudo           appends its argv to sudo.log; runs `tee` and `grep`
#                        with every /etc path moved under root/, and only
#                        logs the rest
#   home/.ssh/primary.pub
make_sandbox() {
  local sandbox
  sandbox=$(mktemp -d)
  mkdir -p "$sandbox/prefix/bin" "$sandbox/bin" "$sandbox/vmbin" \
    "$sandbox/home/.ssh" "$sandbox/vmhome"

  cat >"$sandbox/prefix/bin/ssh" <<STUB
#!$(command -v sh)
for arg; do last=\$arg; done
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

  cat >"$sandbox/bin/termux-clipboard-set" <<STUB
#!$(command -v sh)
cat >"$sandbox/clipboard.txt"
exit "\${STUB_CLIP_EXIT:-0}"
STUB

  cat >"$sandbox/vmbin/sudo" <<STUB
#!$(command -v sh)
printf '%s\n' "\$*" >>"$sandbox/sudo.log"
case "\$1" in tee | grep) ;; *) exit 0 ;; esac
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

  chmod +x "$sandbox/prefix/bin/ssh" "$sandbox/prefix/bin/am" \
    "$sandbox/prefix/bin/ssh-keyscan" "$sandbox/bin/termux-clipboard-set" \
    "$sandbox/vmbin/sudo"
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

# --- tests: usage -----------------------------------------------------------

test_rejects_an_unknown_subcommand() {
  run_script frobnicate 2>/dev/null
  assertEquals 2 "$?"
}

# shUnit2 takes over here: it discovers the test_* functions above and prints
# the run summary.
# shellcheck source=/dev/null
. ./vendor/shunit2
