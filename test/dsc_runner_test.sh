#!/usr/bin/env bash
#
# Tests for the macOS DSC runners
# (home/.chezmoiscripts/darwin/run_onchange_after_zz-dsc-*.sh.tmpl). The admin
# runner applies the admin document as root in one step, and what is asserted
# is how it gets there: through sudo on a terminal, and through macOS's
# administrator dialog when there is none, as when an agent runs
# `chezmoi apply`. The user runner applies the user document without root.
#
# Rendered with `chezmoi execute-template`, which consults no .chezmoiignore,
# so the suite runs on Linux too. A shard may read the font names, which CI has
# no chezmoi config to supply, so the render supplies them. Nothing real is
# reached: HOME points at a sandbox, and stubs stand in for sudo, mise and
# osascript, each logging what it was asked to run.
#
#   mise run test:shunit2 [-- shUnit2 args, e.g. a test_* name filter]
#
# Built on the vendored shUnit2 (vendor/shunit2). Deliberately no `set -e` --
# errexit fights shUnit2.

cd "$(dirname "$0")/.." || exit 1

readonly ROOT="$PWD"
readonly SCRIPTS="$ROOT/home/.chezmoiscripts/darwin"

if ! command -v chezmoi >/dev/null 2>&1; then
  echo "SKIP: chezmoi not available"
  exit 0
fi
if ! command -v perl >/dev/null 2>&1 || ! command -v script >/dev/null 2>&1; then
  echo "SKIP: needs perl's setsid and script(1) to control the terminal"
  exit 0
fi

# --- harness ----------------------------------------------------------------

# Renders a runner template into a temporary file and prints its path.
render() {
  local rendered
  rendered=$(mktemp)
  if ! chezmoi execute-template --source "$ROOT/home" --no-tty \
    --override-data '{"font":"CaskaydiaCove NF","fontpack":"CascadiaCode"}' \
    <"$SCRIPTS/$1" >"$rendered" 2>/dev/null; then
    fail "could not render $1"
  fi
  echo "$rendered"
}

oneTimeSetUp() {
  ADMIN_RUNNER=$(render run_onchange_after_zz-dsc-admin.sh.tmpl)
  USER_RUNNER=$(render run_onchange_after_zz-dsc-user.sh.tmpl)
}

oneTimeTearDown() {
  rm -f "${ADMIN_RUNNER:-}" "${USER_RUNNER:-}"
}

setUp() {
  SANDBOX=$(mktemp -d)
  BIN="$SANDBOX/bin"
  SUDO_LOG="$SANDBOX/sudo.log"
  OSASCRIPT_LOG="$SANDBOX/osascript"
  DSC_APPLY_LOG="$SANDBOX/dsc-apply"
  mkdir -p "$BIN" "$SANDBOX/.local/bin"

  cat >"$BIN/sudo" <<'STUB'
#!/usr/bin/env bash
echo "args: $*" >>"$SUDO_LOG"
STUB
  cat >"$BIN/mise" <<'STUB'
#!/usr/bin/env bash
echo /opt/dsc/dsc
STUB
  # Logs the AppleScript it read from stdin and the arguments passed to its
  # run handler, one per line.
  cat >"$BIN/osascript" <<'STUB'
#!/usr/bin/env bash
[ "$1" = - ] || exit 1
shift
cat >"$OSASCRIPT_LOG.script"
printf '%s\n' "$@" >"$OSASCRIPT_LOG.argv"
STUB
  # Run directly rather than through sudo or osascript, which are stubs that
  # never reach it: so it logs only what runs without root. It keeps a copy of
  # each document it's handed, since the runner deletes its temporary files.
  cat >"$SANDBOX/.local/bin/dsc-apply" <<'STUB'
#!/usr/bin/env bash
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

# Runs the rendered admin runner with no controlling terminal, as under an
# agent.
# setsid refuses a process group leader, which perl may be depending on how
# the suite was started, so a forked child takes the new session.
run_without_terminal() {
  local detach='if (fork) { wait; exit $? >> 8 } setsid() or die "setsid: $!"; exec @ARGV'
  HOME="$SANDBOX" PATH="$BIN:$PATH" SUDO_LOG="$SUDO_LOG" OSASCRIPT_LOG="$OSASCRIPT_LOG" DSC_APPLY_LOG="$DSC_APPLY_LOG" \
    perl -MPOSIX=setsid -e "$detach" \
    bash "$ADMIN_RUNNER" </dev/null >/dev/null 2>&1
}

# Runs a rendered runner on a pseudo-terminal, as from an interactive shell.
run_on_terminal() {
  local runner=$1
  if [ "$(uname -s)" = Darwin ]; then
    HOME="$SANDBOX" PATH="$BIN:$PATH" SUDO_LOG="$SUDO_LOG" OSASCRIPT_LOG="$OSASCRIPT_LOG" DSC_APPLY_LOG="$DSC_APPLY_LOG" \
      script -q /dev/null bash "$runner" </dev/null >/dev/null 2>&1
  else
    HOME="$SANDBOX" PATH="$BIN:$PATH" SUDO_LOG="$SUDO_LOG" OSASCRIPT_LOG="$OSASCRIPT_LOG" DSC_APPLY_LOG="$DSC_APPLY_LOG" \
      script -qec "bash '$runner'" /dev/null </dev/null >/dev/null 2>&1
  fi
}

# --- tests ------------------------------------------------------------------

test_runs_dsc_apply_with_administrator_privileges_without_a_terminal() {
  run_without_terminal
  assertContains "$(cat "$OSASCRIPT_LOG.script")" \
    'with administrator privileges'
  assertEquals "$SANDBOX/.local/bin/dsc-apply"$'\n'/opt/dsc/dsc \
    "$(head -n 2 "$OSASCRIPT_LOG.argv")"
}

test_runs_dsc_apply_in_a_clean_environment_without_a_terminal() {
  run_without_terminal
  assertContains "$(cat "$OSASCRIPT_LOG.script")" '"/usr/bin/env -i '
}

test_merges_dsc_apply_s_stderr_into_stdout_without_a_terminal() {
  run_without_terminal
  assertContains "$(cat "$OSASCRIPT_LOG.script")" '" 2>&1"'
}

test_names_the_command_in_the_administrator_dialog() {
  local tilde='~'
  run_without_terminal
  assertContains "$(tail -n 1 "$OSASCRIPT_LOG.argv")" \
    "$tilde/.local/bin/dsc-apply --dsc /opt/dsc/dsc --document"
}

test_leaves_the_prompt_to_sudo_on_a_terminal() {
  run_on_terminal "$ADMIN_RUNNER"
  assertEquals \
    "args: $SANDBOX/.local/bin/dsc-apply --dsc /opt/dsc/dsc --document" \
    "$(sed 's/ [^ ]*$//' "$SUDO_LOG")"
}

test_applies_the_user_document_without_root() {
  run_on_terminal "$USER_RUNNER"
  assertContains "$(cat "$DSC_APPLY_LOG.documents" 2>/dev/null)" \
    'securityContext: restricted'
}

test_leaves_the_user_document_to_the_user_runner() {
  run_on_terminal "$ADMIN_RUNNER"
  assertNotContains "$(cat "$DSC_APPLY_LOG.documents" 2>/dev/null)" \
    'securityContext: restricted'
}

# shUnit2 takes over here: it discovers the test_* functions above and prints
# the run summary.
# shellcheck source=/dev/null
. ./vendor/shunit2
