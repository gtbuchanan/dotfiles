#!/usr/bin/env bash
#
# Tests for the Termux bw wrapper (home/dot_local/bin/wrappers/executable_bw),
# which runs the Bitwarden CLI with the cached session in its environment and
# nowhere else.
#
# The wrapper reaches the session helper through HOME and the real bw through
# PNPM_HOME, so each test points both at a sandbox holding stubs:
#   home/.local/bin/bw-session-termux
#                        logs each call to session.log; prints SESSION, or
#                        fails when $STUB_SESSION_FAILS is set
#   pnpm/bin/bw          writes its argv to bw.args, one per line, and the
#                        BW_SESSION it saw (or <unset>) to bw.session; exits
#                        $STUB_BW_EXIT
# It is run with `bash` rather than through its shebang, which names Termux's
# bash and exists nowhere else.
#
#   mise run test:shunit2 [-- shUnit2 args, e.g. a test_* name filter]
#
# Built on the vendored shUnit2 (vendor/shunit2): each behavior is a `test_*`
# function, discovered and summarized by the framework. Deliberately no `set -e`
# -- errexit fights shUnit2.

cd "$(dirname "$0")/.." || exit 1

readonly ROOT="$PWD"
readonly WRAPPER="$ROOT/home/dot_local/bin/wrappers/executable_bw"

# --- harness ----------------------------------------------------------------

make_sandbox() {
  local sandbox sh
  sandbox=$(mktemp -d)
  sh=$(command -v sh)
  mkdir -p "$sandbox/home/.local/bin" "$sandbox/pnpm/bin"

  cat >"$sandbox/home/.local/bin/bw-session-termux" <<STUB
#!$sh
printf '%s\n' "\$*" >>"$sandbox/session.log"
[ -z "\${STUB_SESSION_FAILS:-}" ] || exit 1
printf SESSION
STUB

  cat >"$sandbox/pnpm/bin/bw" <<STUB
#!$sh
for arg in "\$@"; do printf '%s\n' "\$arg"; done >"$sandbox/bw.args"
printf '%s\n' "\${BW_SESSION-<unset>}" >"$sandbox/bw.session"
exit "\${STUB_BW_EXIT:-0}"
STUB

  chmod +x "$sandbox/home/.local/bin/bw-session-termux" "$sandbox/pnpm/bin/bw"
  printf '%s\n' "$sandbox"
}

# Clears BW_SESSION so a test sets it only when it is the subject, whatever the
# environment running the suite exports.
run_wrapper() {
  (
    unset BW_SESSION
    eval "${WRAPPER_ENV:-}"
    HOME="$SANDBOX/home" PNPM_HOME="$SANDBOX/pnpm" bash "$WRAPPER" "$@" \
      2>"$SANDBOX/stderr"
  )
}

session_seen() { cat "$SANDBOX/bw.session" 2>/dev/null; }

setUp() {
  SANDBOX=$(make_sandbox)
  WRAPPER_ENV=
}

tearDown() {
  rm -rf "$SANDBOX"
}

# --- tests ------------------------------------------------------------------

test_hands_bw_the_session_for_get() {
  run_wrapper get item 'Some Item'

  assertEquals SESSION "$(session_seen)"
}

test_hands_bw_the_session_for_list() {
  run_wrapper list items --search x

  assertEquals SESSION "$(session_seen)"
}

test_finds_the_subcommand_after_global_flags() {
  run_wrapper --raw --nointeraction get item 'Some Item'

  assertEquals SESSION "$(session_seen)"
}

test_passes_arguments_through_unchanged() {
  run_wrapper get item 'Claude Code Token - Agent Sandbox'

  assertEquals "$(printf '%s\n' get item 'Claude Code Token - Agent Sandbox')" \
    "$(cat "$SANDBOX/bw.args" 2>/dev/null)"
}

# Every unlock costs a fingerprint, so a command that cannot use the session
# must not raise one.
test_leaves_status_without_a_session() {
  run_wrapper status

  assertEquals '<unset>' "$(session_seen)"
}

test_does_not_unlock_for_status() {
  run_wrapper status

  assertFalse 'unlocked the vault' "[ -e '$SANDBOX/session.log' ]"
}

test_does_not_unlock_for_help() {
  run_wrapper --help

  assertFalse 'unlocked the vault' "[ -e '$SANDBOX/session.log' ]"
}

# A caller that already holds a session keeps it, and pays no second prompt.
test_keeps_a_session_the_caller_supplied() {
  WRAPPER_ENV='export BW_SESSION=CALLER' run_wrapper get item x

  assertEquals CALLER "$(session_seen)"
}

test_does_not_unlock_when_the_caller_supplied_a_session() {
  WRAPPER_ENV='export BW_SESSION=CALLER' run_wrapper get item x

  assertFalse 'unlocked the vault' "[ -e '$SANDBOX/session.log' ]"
}

test_does_not_unlock_when_the_session_is_passed_as_a_flag() {
  run_wrapper get item x --session CALLER

  assertFalse 'unlocked the vault' "[ -e '$SANDBOX/session.log' ]"
}

test_exits_with_the_status_of_bw() {
  STUB_BW_EXIT=3 run_wrapper status
  assertEquals 3 "$?"
}

test_fails_when_the_vault_does_not_unlock() {
  STUB_SESSION_FAILS=1 run_wrapper get item x
  assertNotEquals 0 "$?"
}

test_does_not_run_bw_when_the_vault_does_not_unlock() {
  STUB_SESSION_FAILS=1 run_wrapper get item x

  assertFalse 'ran bw' "[ -e '$SANDBOX/bw.args' ]"
}

# shUnit2 takes over here: it discovers the test_* functions above and prints
# the run summary.
# shellcheck source=/dev/null
. ./vendor/shunit2
