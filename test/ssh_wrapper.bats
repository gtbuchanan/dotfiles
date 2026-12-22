#!/usr/bin/env bats
#
# Tests for the Termux ssh wrapper (home/dot_local/bin/wrappers/executable_ssh),
# which makes a plain `ssh` start and seed ssh-agent the way Termux's `ssha`
# does.
#
# The wrapper reaches Termux only through TERMUX__PREFIX, so each test points
# that at a sandbox holding stubs of source-ssh-agent.sh and the real ssh. The
# agent stub exports a socket path and records that it ran; the ssh stub
# records what it was given and what it saw. The wrapper is run with `sh`
# rather than through its shebang, which names Termux's sh and exists nowhere
# else, so the suite runs on any CI leg.

bats_load_library bats-support
bats_load_library bats-assert

WRAPPER="$BATS_TEST_DIRNAME/../home/dot_local/bin/wrappers/executable_ssh"
PREFIX_DIR="$BATS_TEST_TMPDIR/prefix"

# Builds the sandbox prefix with a stubbed agent script and ssh binary. The
# ssh stub exits with $STUB_SSH_EXIT, defaulting to 0.
make_prefix() {
  mkdir -p "$PREFIX_DIR/libexec" "$PREFIX_DIR/bin"

  cat >"$PREFIX_DIR/libexec/source-ssh-agent.sh" <<STUB
echo sourced >>"$PREFIX_DIR/agent.log"
export SSH_AUTH_SOCK="$PREFIX_DIR/agent.socket"
STUB

  cat >"$PREFIX_DIR/bin/ssh" <<STUB
#!$(command -v sh)
for arg in "\$@"; do printf '%s\n' "\$arg"; done >"$PREFIX_DIR/ssh.args"
printf '%s\n' "\${SSH_AUTH_SOCK:-}" >"$PREFIX_DIR/ssh.sock"
exit "\${STUB_SSH_EXIT:-0}"
STUB
  chmod +x "$PREFIX_DIR/bin/ssh"
}

run_wrapper() {
  TERMUX__PREFIX="$PREFIX_DIR" sh "$WRAPPER" "$@"
}

@test "passes arguments to the prefix ssh verbatim" {
  make_prefix
  run_wrapper -p 2222 host 'echo "two words"'

  run cat "$PREFIX_DIR/ssh.args"
  assert_output "$(printf '%s\n' -p 2222 host 'echo "two words"')"
}

@test "runs ssh with the agent socket from the agent script" {
  make_prefix
  run_wrapper host

  run cat "$PREFIX_DIR/ssh.sock"
  assert_output "$PREFIX_DIR/agent.socket"
}

@test "ensures the agent once per invocation" {
  make_prefix
  run_wrapper host

  run cat "$PREFIX_DIR/agent.log"
  assert_output 'sourced'
}

@test "exits with the status of ssh" {
  make_prefix
  STUB_SSH_EXIT=255 run run_wrapper host

  assert_failure 255
}
