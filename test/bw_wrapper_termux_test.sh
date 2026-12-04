#!/usr/bin/env bash
#
# Tests for the Termux bw wrapper (home/dot_local/bin/wrappers/executable_bw),
# which runs the Bitwarden CLI with the cached session in its environment and
# nowhere else, and manages that cache as `bw session`.
#
# The wrapper reaches the session cache through the library under HOME and the
# real bw through PNPM_HOME, so each test points both at a sandbox holding
# stubs:
#   home/.local/lib/bw-session-termux.sh
#                        defines cmd_get, which logs `get` to session.log and
#                        prints SESSION (or fails when $STUB_SESSION_FAILS is
#                        set), and cmd_check/lock/reset/status, which log their
#                        name and print it
#   pnpm/bin/bw          writes its argv to bw.args, one per line, and the
#                        BW_SESSION it saw (or <unset>) to bw.session; exits
#                        $STUB_BW_EXIT
# The library itself, which drives the Android keystore and fingerprint
# dialogs, is not exercised here.
#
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
  mkdir -p "$sandbox/home/.local/lib" "$sandbox/pnpm/bin"

  cat >"$sandbox/home/.local/lib/bw-session-termux.sh" <<STUB
cmd_get() {
  printf 'get\n' >>"$sandbox/session.log"
  [ -z "\${STUB_SESSION_FAILS:-}" ] || exit 1
  printf SESSION
}
cmd_check() { printf 'check\n' >>"$sandbox/session.log"; printf 'check\n'; }
cmd_lock() { printf 'lock\n' >>"$sandbox/session.log"; printf 'lock\n'; }
cmd_reset() { printf 'reset\n' >>"$sandbox/session.log"; printf 'reset\n'; }
cmd_status() { printf 'status\n' >>"$sandbox/session.log"; printf 'status\n'; }
STUB

  cat >"$sandbox/pnpm/bin/bw" <<STUB
#!$sh
for arg in "\$@"; do printf '%s\n' "\$arg"; done >"$sandbox/bw.args"
printf '%s\n' "\${BW_SESSION-<unset>}" >"$sandbox/bw.session"
exit "\${STUB_BW_EXIT:-0}"
STUB

  chmod +x "$sandbox/pnpm/bin/bw"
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
session_log() { cat "$SANDBOX/session.log" 2>/dev/null; }

setUp() {
  SANDBOX=$(make_sandbox)
  WRAPPER_ENV=
}

tearDown() {
  rm -rf "$SANDBOX"
}

# --- tests: running bw ------------------------------------------------------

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

  assertNull "$(session_log)"
}

test_does_not_unlock_for_help() {
  run_wrapper --help

  assertNull "$(session_log)"
}

# A caller that already holds a session keeps it, and pays no second prompt.
test_keeps_a_session_the_caller_supplied() {
  WRAPPER_ENV='export BW_SESSION=CALLER' run_wrapper get item x

  assertEquals CALLER "$(session_seen)"
}

test_does_not_unlock_when_the_caller_supplied_a_session() {
  WRAPPER_ENV='export BW_SESSION=CALLER' run_wrapper get item x

  assertNull "$(session_log)"
}

test_does_not_unlock_when_the_session_is_passed_as_a_flag() {
  run_wrapper get item x --session CALLER

  assertNull "$(session_log)"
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

# --- tests: bw session ------------------------------------------------------

test_session_key_prints_the_session() {
  assertEquals SESSION "$(run_wrapper session key)"
}

test_session_check_checks_the_cache() {
  run_wrapper session check >/dev/null

  assertEquals check "$(session_log)"
}

test_session_status_reports_the_cache() {
  run_wrapper session status >/dev/null

  assertEquals status "$(session_log)"
}

test_session_lock_locks_the_cache() {
  run_wrapper session lock >/dev/null

  assertEquals lock "$(session_log)"
}

test_session_reset_resets_the_cache() {
  run_wrapper session reset >/dev/null

  assertEquals reset "$(session_log)"
}

test_session_commands_do_not_reach_bw() {
  run_wrapper session status >/dev/null

  assertFalse 'ran bw' "[ -e '$SANDBOX/bw.args' ]"
}

# No default: a bare `bw session` that printed the key would put it on a
# terminal by accident.
test_bare_session_fails() {
  run_wrapper session >/dev/null
  assertNotEquals 0 "$?"
}

test_bare_session_prints_no_session() {
  assertNull "$(run_wrapper session)"
}

test_unknown_session_command_fails() {
  run_wrapper session frobnicate >/dev/null
  assertNotEquals 0 "$?"
}

# shUnit2 takes over here: it discovers the test_* functions above and prints
# the run summary.
# shellcheck source=/dev/null
. ./vendor/shunit2
