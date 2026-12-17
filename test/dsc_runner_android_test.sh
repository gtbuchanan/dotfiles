#!/usr/bin/env bash
#
# Tests for the Termux DSC runner
# (home/.chezmoiscripts/android/run_after_zz-dsc-user.sh.tmpl).
# Termux has no root, and everything it configures is the user's own, so the
# runner applies the user document alone and without elevation.
#
# Rendered with `chezmoi execute-template`, which consults no .chezmoiignore,
# so the suite runs off Termux too. A shard for the host's OS may read the host
# type and the font names, which CI has no chezmoi config to supply, so the
# render supplies them.
# Nothing real is reached: HOME points at a
# sandbox, and stubs stand in for mise and dsc-apply.
#
#   mise run test:shunit2 [-- shUnit2 args, e.g. a test_* name filter]
#
# Built on the vendored shUnit2 (vendor/shunit2). Deliberately no `set -e` --
# errexit fights shUnit2.

cd "$(dirname "$0")/.." || exit 1

readonly ROOT="$PWD"
readonly SCRIPTS="$ROOT/home/.chezmoiscripts/android"

if ! command -v chezmoi >/dev/null 2>&1; then
  echo "SKIP: chezmoi not available"
  exit 0
fi

# --- harness ----------------------------------------------------------------

oneTimeSetUp() {
  USER_RUNNER=$(mktemp)
  if ! chezmoi execute-template --source "$ROOT/home" --no-tty \
    --override-data '{"font":"CaskaydiaCove NF","fontpack":"CascadiaCode","hosttype":"personal"}' \
    <"$SCRIPTS/run_after_zz-dsc-user.sh.tmpl" \
    >"$USER_RUNNER" 2>/dev/null; then
    fail "could not render the user runner"
  fi
}

oneTimeTearDown() {
  rm -f "${USER_RUNNER:-}"
}

setUp() {
  SANDBOX=$(mktemp -d)
  BIN="$SANDBOX/bin"
  DSC_APPLY_LOG="$SANDBOX/dsc-apply"
  mkdir -p "$BIN" "$SANDBOX/.local/bin"

  cat >"$BIN/mise" <<'STUB'
#!/usr/bin/env bash
echo /opt/dsc/dsc
STUB
  # Logs its arguments, and keeps a copy of the document it's handed, since
  # the runner deletes its temporary files.
  cat >"$SANDBOX/.local/bin/dsc-apply" <<'STUB'
#!/usr/bin/env bash
printf '%s\n' "$@" >"$DSC_APPLY_LOG.argv"
while [ $# -gt 0 ]; do
  [ "$1" = --document ] && cat "$2" >>"$DSC_APPLY_LOG.documents"
  shift
done
STUB
  chmod +x "$BIN"/* "$SANDBOX/.local/bin/dsc-apply"
}

tearDown() {
  rm -rf "$SANDBOX"
}

run_user_runner() {
  HOME="$SANDBOX" PATH="$BIN:$PATH" DSC_APPLY_LOG="$DSC_APPLY_LOG" \
    bash "$USER_RUNNER" </dev/null >/dev/null 2>&1
}

# --- tests ------------------------------------------------------------------

test_applies_the_user_document() {
  run_user_runner
  assertContains "$(cat "$DSC_APPLY_LOG.documents" 2>/dev/null)" \
    'securityContext: restricted'
}

test_hands_dsc_apply_the_real_dsc() {
  run_user_runner
  assertEquals --dsc$'\n'/opt/dsc/dsc \
    "$(head -n 2 "$DSC_APPLY_LOG.argv" 2>/dev/null)"
}

# shUnit2 takes over here: it discovers the test_* functions above and prints
# the run summary.
# shellcheck source=/dev/null
. ./vendor/shunit2
