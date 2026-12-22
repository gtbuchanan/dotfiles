#!/usr/bin/env bats
#
# Tests for the Termux pkl wrapper (home/dot_local/bin/executable_pkl), which
# launches the glibc pkl build the Termux DSC document installs and patches.
# Direct exec still fails on bionic's libc.so, so the wrapper runs it through
# grun, and what is asserted is the command grun is handed. HOME points at a
# sandbox, and a stub grun logs its arguments.

bats_load_library bats-support
bats_load_library bats-assert

WRAPPER="$BATS_TEST_DIRNAME/../home/dot_local/bin/executable_pkl"

# Stubs grun into the test's sandbox, logging each argument on its own line.
stub_grun() {
  mkdir -p "$BATS_TEST_TMPDIR/bin"
  cat >"$BATS_TEST_TMPDIR/bin/grun" <<'STUB'
#!/usr/bin/env bash
printf '%s\n' "$@" >"$GRUN_LOG"
STUB
  chmod +x "$BATS_TEST_TMPDIR/bin/grun"
}

run_wrapper() {
  HOME="$BATS_TEST_TMPDIR" PATH="$BATS_TEST_TMPDIR/bin:$PATH" \
    GRUN_LOG="$BATS_TEST_TMPDIR/grun.log" bash "$WRAPPER" "$@"
}

@test "runs the installed pkl through grun" {
  stub_grun
  run_wrapper --version

  run head -n 1 "$BATS_TEST_TMPDIR/grun.log"
  assert_output "$BATS_TEST_TMPDIR/.local/share/pkl/release/pkl"
}

@test "passes its arguments through unchanged" {
  stub_grun
  run_wrapper eval 'a b.pkl'

  run tail -n +2 "$BATS_TEST_TMPDIR/grun.log"
  assert_output $'eval\na b.pkl'
}
