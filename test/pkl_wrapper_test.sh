#!/usr/bin/env bash
#
# Tests for the Termux pkl wrapper (home/dot_local/bin/executable_pkl), which
# launches the glibc pkl build the Termux DSC document installs and patches.
# Direct exec still fails on bionic's libc.so, so the wrapper runs it through
# grun, and what is asserted is the command grun is handed. HOME points at a
# sandbox, and a stub grun logs its arguments.
#
#   mise run test:shunit2 [-- shUnit2 args, e.g. a test_* name filter]
#
# Built on the vendored shUnit2 (vendor/shunit2). Deliberately no `set -e` --
# errexit fights shUnit2.

cd "$(dirname "$0")/.." || exit 1

readonly WRAPPER="$PWD/home/dot_local/bin/executable_pkl"

# --- harness ----------------------------------------------------------------

setUp() {
  SANDBOX=$(mktemp -d)
  mkdir -p "$SANDBOX/bin"
  cat >"$SANDBOX/bin/grun" <<'STUB'
#!/usr/bin/env bash
printf '%s\n' "$@" >"$GRUN_LOG"
STUB
  chmod +x "$SANDBOX/bin/grun"
}

tearDown() {
  rm -rf "$SANDBOX"
}

run_wrapper() {
  HOME="$SANDBOX" PATH="$SANDBOX/bin:$PATH" GRUN_LOG="$SANDBOX/grun.log" \
    bash "$WRAPPER" "$@" >/dev/null 2>&1
}

# --- tests ------------------------------------------------------------------

test_runs_the_installed_pkl_through_grun() {
  run_wrapper --version
  assertEquals "$SANDBOX/.local/share/pkl/release/pkl" \
    "$(head -n 1 "$SANDBOX/grun.log" 2>/dev/null)"
}

test_passes_its_arguments_through_unchanged() {
  run_wrapper eval 'a b.pkl'
  assertEquals $'eval\na b.pkl' "$(tail -n +2 "$SANDBOX/grun.log" 2>/dev/null)"
}

# shUnit2 takes over here: it discovers the test_* functions above and prints
# the run summary.
# shellcheck source=/dev/null
. ./vendor/shunit2
