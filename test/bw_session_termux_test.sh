#!/usr/bin/env bash
#
# Tests for the Termux bw session cache (home/dot_local/lib/bw-session-termux.sh),
# which seals the Bitwarden session key under a KEK derived from a hardware
# keystore signature.
#
# Each test sources the library into a subshell whose PATH leads with a sandbox
# of stubs:
#   termux-keystore   lists the library's alias as present; `sign` prints
#                     $STUB_SIGNATURE (empty by default) and exits 0, which is
#                     how the real command reports a failed sign
#   termux-dialog     answers the master-password dialog with `pw`
#   bw (as $BW)       `unlock` prints KEY
# The fingerprint gate is skipped through BW_SESSION_NO_BIOMETRIC.
#
#   mise run test:shunit2 [-- shUnit2 args, e.g. a test_* name filter]
#
# Built on the vendored shUnit2 (vendor/shunit2). Deliberately no `set -e` --
# errexit fights shUnit2.

cd "$(dirname "$0")/.." || exit 1

readonly ROOT="$PWD"
readonly LIBRARY="$ROOT/home/dot_local/lib/bw-session-termux.sh"

# --- harness ----------------------------------------------------------------

make_sandbox() {
  local sandbox sh
  sandbox=$(mktemp -d)
  sh=$(command -v sh)
  mkdir -p "$sandbox/bin" "$sandbox/state"

  cat >"$sandbox/bin/termux-keystore" <<STUB
#!$sh
case "\$1" in
list) printf '[{"alias":"bw-session-kek"}]\n' ;;
sign) cat >/dev/null; printf '%s' "\${STUB_SIGNATURE:-}" ;;
esac
exit 0
STUB

  cat >"$sandbox/bin/termux-dialog" <<STUB
#!$sh
printf '{"text":"pw"}\n'
STUB

  cat >"$sandbox/bin/bw" <<STUB
#!$sh
[ "\$1" = unlock ] && printf KEY
exit 0
STUB

  chmod +x "$sandbox/bin/"*
  printf '%s\n' "$sandbox"
}

# Runs `bw session key` the way the wrapper does: errexit on, die exiting.
run_get() {
  (
    set -euo pipefail
    die() {
      printf '%s\n' "$1" >&2
      exit 1
    }
    export PATH="$SANDBOX/bin:$PATH" XDG_STATE_HOME="$SANDBOX/state"
    export BW_SESSION_NO_BIOMETRIC=1
    BW="$SANDBOX/bin/bw"
    # shellcheck source=home/dot_local/lib/bw-session-termux.sh
    . "$LIBRARY"
    cmd_get
  ) 2>"$SANDBOX/stderr"
}

cache_file() { printf '%s' "$SANDBOX/state/bw-session/session.enc"; }

setUp() {
  SANDBOX=$(make_sandbox)
  unset STUB_SIGNATURE
}

tearDown() {
  rm -rf "$SANDBOX"
}

# --- tests: empty keystore signature -----------------------------------------

# termux-keystore reports a failed sign by printing nothing and exiting 0. Hashed
# blindly, that becomes sha256(""), a public constant: a session sealed under it
# opens anywhere.
test_does_not_cache_the_session_under_an_empty_signature() {
  run_get >/dev/null

  assertFalse 'wrote a cache' "[ -e '$(cache_file)' ]"
}

test_fails_when_the_keystore_returns_no_signature() {
  run_get >/dev/null
  assertNotEquals 0 "$?"
}

# shUnit2 takes over here: it discovers the test_* functions above and prints
# the run summary.
# shellcheck source=/dev/null
. ./vendor/shunit2
