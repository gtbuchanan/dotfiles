#!/usr/bin/env bash
#
# Tests for avf (home/dot_local/bin/executable_avf), which drives
# the Debian VM of Android's Linux Terminal app from Termux.
#
# `bootstrap` puts a one-time setup command on the clipboard for the user to
# paste into the VM, so these tests capture what the clipboard stub received
# and then run that command in a sandbox. Inside it, `sudo` is a stub that
# records each privileged call, and the stdin it was handed, instead of running
# it; everything unprivileged runs for real against the sandbox HOME.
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
#   prefix/bin/ssh       answers `-G avf` with port $STUB_SSH_PORT
#                        (default 2222)
#   bin/termux-clipboard-set
#                        saves stdin to clipboard.txt; exits $STUB_CLIP_EXIT
#   vmbin/sudo           appends its argv to sudo.log, and the stdin of a
#                        `tee` call to tee.<path with / as _>
#   home/.ssh/primary.pub
make_sandbox() {
  local sandbox
  sandbox=$(mktemp -d)
  mkdir -p "$sandbox/prefix/bin" "$sandbox/bin" "$sandbox/vmbin" \
    "$sandbox/home/.ssh" "$sandbox/vmhome"

  cat >"$sandbox/prefix/bin/ssh" <<STUB
#!$(command -v sh)
[ "\$1 \$2" = '-G avf' ] || exit 255
printf 'user droid\nhostname localhost\nport %s\n' "\${STUB_SSH_PORT:-2222}"
STUB

  cat >"$sandbox/bin/termux-clipboard-set" <<STUB
#!$(command -v sh)
cat >"$sandbox/clipboard.txt"
exit "\${STUB_CLIP_EXIT:-0}"
STUB

  cat >"$sandbox/vmbin/sudo" <<STUB
#!$(command -v sh)
printf '%s\n' "\$*" >>"$sandbox/sudo.log"
if [ "\$1" = tee ]; then
  cat >"$sandbox/tee.\$(printf '%s' "\$2" | tr / _)"
fi
exit 0
STUB

  chmod +x "$sandbox/prefix/bin/ssh" "$sandbox/bin/termux-clipboard-set" \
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
    "$(cat "$SANDBOX/tee._etc_ssh_sshd_config.d_avf.conf" 2>/dev/null)" \
    'Port 2345'
}

test_bootstrap_command_disables_password_logins() {
  run_script bootstrap 2>/dev/null
  run_in_vm

  assertContains \
    "$(cat "$SANDBOX/tee._etc_ssh_sshd_config.d_avf.conf" 2>/dev/null)" \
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

# --- tests: usage -----------------------------------------------------------

test_rejects_an_unknown_subcommand() {
  run_script frobnicate 2>/dev/null
  assertEquals 2 "$?"
}

# shUnit2 takes over here: it discovers the test_* functions above and prints
# the run summary.
# shellcheck source=/dev/null
. ./vendor/shunit2
