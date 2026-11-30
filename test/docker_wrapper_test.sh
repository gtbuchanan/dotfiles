#!/usr/bin/env bash
#
# Tests for the Termux docker wrapper
# (home/dot_local/bin/wrappers/executable_docker), which points Termux's docker
# CLI at the daemon in the Debian VM of Android's Terminal app.
#
# The wrapper reaches Termux only through TERMUX__PREFIX and PATH, so each
# test points them at a sandbox. Its docker stub records the arguments and the
# DOCKER_HOST it was given; its avf stub records each call. The wrapper is run
# with `sh` rather than through its shebang, which names Termux's sh and exists
# nowhere else, so the suite runs on any CI leg.
#
#   mise run test:shunit2 [-- shUnit2 args, e.g. a test_* name filter]
#
# Built on the vendored shUnit2 (vendor/shunit2): each behavior is a `test_*`
# function, discovered and summarized by the framework. Deliberately no `set -e`
# -- errexit fights shUnit2.

cd "$(dirname "$0")/.." || exit 1

readonly ROOT="$PWD"
readonly WRAPPER="$ROOT/home/dot_local/bin/wrappers/executable_docker"

# --- harness ----------------------------------------------------------------

# Builds a sandbox and prints its path. It holds:
#   prefix/bin/docker    writes its argv to docker.args, one per line, and
#                        DOCKER_HOST (or <unset>) to docker.host; exits
#                        $STUB_DOCKER_EXIT
#   bin/avf              appends its argv to avf.log; exits $STUB_AVF_EXIT
make_sandbox() {
  local sandbox
  sandbox=$(mktemp -d)
  mkdir -p "$sandbox/prefix/bin" "$sandbox/bin"

  cat >"$sandbox/prefix/bin/docker" <<STUB
#!$(command -v sh)
for arg in "\$@"; do printf '%s\n' "\$arg"; done >"$sandbox/docker.args"
printf '%s\n' "\${DOCKER_HOST-<unset>}" >"$sandbox/docker.host"
exit "\${STUB_DOCKER_EXIT:-0}"
STUB

  cat >"$sandbox/bin/avf" <<STUB
#!$(command -v sh)
printf '%s\n' "\$*" >>"$sandbox/avf.log"
exit "\${STUB_AVF_EXIT:-0}"
STUB

  chmod +x "$sandbox/prefix/bin/docker" "$sandbox/bin/avf"
  printf '%s\n' "$sandbox"
}

# Clears both variables so a test sets only the one it is about, whatever
# the environment running the suite exports.
run_wrapper() {
  (
    unset DOCKER_HOST DOCKER_CONTEXT
    eval "${WRAPPER_ENV:-}"
    TERMUX__PREFIX="$SANDBOX/prefix" PATH="$SANDBOX/bin:$PATH" \
      sh "$WRAPPER" "$@"
  )
}

setUp() {
  SANDBOX=$(make_sandbox)
  WRAPPER_ENV=
}

tearDown() {
  rm -rf "$SANDBOX"
}

# --- tests ------------------------------------------------------------------

test_points_docker_at_the_vm() {
  run_wrapper ps

  assertEquals 'ssh://avf' "$(cat "$SANDBOX/docker.host" 2>/dev/null)"
}

test_mounts_code_in_the_vm_before_docker_runs() {
  run_wrapper ps

  assertEquals mount "$(cat "$SANDBOX/avf.log" 2>/dev/null)"
}

test_passes_arguments_to_the_prefix_docker_verbatim() {
  run_wrapper run --rm busybox sh -c 'echo "two words"'

  assertEquals \
    "$(printf '%s\n' run --rm busybox sh -c 'echo "two words"')" \
    "$(cat "$SANDBOX/docker.args" 2>/dev/null)"
}

test_keeps_a_docker_host_already_set() {
  WRAPPER_ENV='export DOCKER_HOST=tcp://elsewhere:2375'

  run_wrapper ps

  assertEquals 'tcp://elsewhere:2375' "$(cat "$SANDBOX/docker.host" 2>/dev/null)"
}

test_leaves_the_vm_alone_when_another_host_is_set() {
  WRAPPER_ENV='export DOCKER_HOST=tcp://elsewhere:2375'

  run_wrapper ps

  assertFalse 'avf was called' "[ -e '$SANDBOX/avf.log' ]"
}

# DOCKER_HOST would override the context, which docker only warns about.
test_sets_no_docker_host_under_a_chosen_context() {
  WRAPPER_ENV='export DOCKER_CONTEXT=elsewhere'

  run_wrapper ps

  assertEquals '<unset>' "$(cat "$SANDBOX/docker.host" 2>/dev/null)"
}

test_leaves_the_vm_alone_under_a_chosen_context() {
  WRAPPER_ENV='export DOCKER_CONTEXT=elsewhere'

  run_wrapper ps

  assertFalse 'avf was called' "[ -e '$SANDBOX/avf.log' ]"
}

test_skips_docker_when_the_vm_does_not_come_up() {
  STUB_AVF_EXIT=1 run_wrapper ps

  assertFalse 'docker ran' "[ -e '$SANDBOX/docker.args' ]"
}

test_exits_with_the_status_of_avf_when_the_vm_does_not_come_up() {
  STUB_AVF_EXIT=3 run_wrapper ps
  assertEquals 3 "$?"
}

test_exits_with_the_status_of_docker() {
  STUB_DOCKER_EXIT=125 run_wrapper ps
  assertEquals 125 "$?"
}

# shUnit2 takes over here: it discovers the test_* functions above and prints
# the run summary.
# shellcheck source=/dev/null
. ./vendor/shunit2
