#!/usr/bin/env bash
#
# Tests for the Termux ssh-agent start hook (home/private_dot_ssh/start_agent.sh),
# which seeds the agent with SSH keys read from the Bitwarden vault.
#
# Termux's source-ssh-agent.sh sources the hook into the shell of every `ssha`,
# `ssh` and `gt` wrapper, so whatever it leaves in that shell's environment
# reaches ssh and everything ssh or gt runs. Each test sources it under `sh`
# with HOME and PATH pointed at a sandbox of stubs:
#   home/.local/bin/wrappers/bw   `session key` prints SESSION, or fails
#                                 when $STUB_UNLOCK_FAILS is set
#   bin/bw                        appends the BW_SESSION it saw (or <unset>) to
#                                 bw.sessions; `list items` prints one item
#                                 holding an SSH key, `get item` prints it
#   bin/ssh-add                   consumes the key on stdin
#
#   mise run test:shunit2 [-- shUnit2 args, e.g. a test_* name filter]
#
# Built on the vendored shUnit2 (vendor/shunit2). Deliberately no `set -e` --
# errexit fights shUnit2.

cd "$(dirname "$0")/.." || exit 1

readonly ROOT="$PWD"
readonly HOOK="$ROOT/home/private_dot_ssh/start_agent.sh"

# --- harness ----------------------------------------------------------------

make_sandbox() {
  local sandbox sh
  sandbox=$(mktemp -d)
  sh=$(command -v sh)
  mkdir -p "$sandbox/bin" "$sandbox/home/.local/bin/wrappers"

  cat >"$sandbox/home/.local/bin/wrappers/bw" <<STUB
#!$sh
[ -z "\${STUB_UNLOCK_FAILS:-}" ] || exit 1
printf SESSION
STUB

  cat >"$sandbox/bin/bw" <<STUB
#!$sh
printf '%s\n' "\${BW_SESSION-<unset>}" >>"$sandbox/bw.sessions"
case "\$1" in
list) printf '[{"id":"k1","sshKey":{"privateKey":"KEY"}}]\n' ;;
get) printf '{"id":"k1","sshKey":{"privateKey":"KEY"}}\n' ;;
esac
exit 0
STUB

  cat >"$sandbox/bin/ssh-add" <<STUB
#!$sh
cat >/dev/null
STUB

  chmod +x "$sandbox/bin/"* "$sandbox/home/.local/bin/wrappers/bw"
  printf '%s\n' "$sandbox"
}

# Sources the hook and loads keys, then reports the value the sourcing shell
# is left holding in the variable named $1, or <unset>.
left_after_loading() {
  (
    unset BW_SESSION
    HOME="$SANDBOX/home" PATH="$SANDBOX/bin:$PATH" sh -c '
      . "$1"
      _bw_ssh_add
      eval "printf %s \"\${$2-<unset>}\""
    ' sh "$HOOK" "$1"
  )
}

sessions_seen() { sort -u "$SANDBOX/bw.sessions" 2>/dev/null; }

setUp() {
  SANDBOX=$(make_sandbox)
}

tearDown() {
  rm -rf "$SANDBOX"
}

# --- tests ------------------------------------------------------------------

test_leaves_no_session_in_the_sourcing_shell() {
  assertEquals '<unset>' "$(left_after_loading BW_SESSION)"
}

test_leaves_no_session_variable_when_the_vault_does_not_unlock() {
  assertEquals '<unset>' "$(STUB_UNLOCK_FAILS=1 left_after_loading _bw_session)"
}

test_hands_bw_the_session_on_every_call() {
  left_after_loading BW_SESSION >/dev/null

  assertEquals SESSION "$(sessions_seen)"
}

# shUnit2 takes over here: it discovers the test_* functions above and prints
# the run summary.
# shellcheck source=/dev/null
. ./vendor/shunit2
