#!/usr/bin/env bats
#
# Tests for the macOS DSC runners
# (home/.chezmoiscripts/darwin/run_*_zz-dsc-*.sh.tmpl). The admin
# runner applies the admin document as root in one step, and what is asserted
# is how it gets there: through sudo on a terminal, and through macOS's
# administrator dialog when there is none, as when an agent runs
# `chezmoi apply`. The user runner applies the user document without root.
#
# Rendered with `chezmoi execute-template`, which consults no .chezmoiignore,
# so the suite runs on Linux too. A shard may read the font names or the code
# directory, which CI has no chezmoi config to supply, so the render supplies
# them. Nothing real is reached: HOME points at a sandbox, and stubs stand in
# for sudo, mise and osascript, each logging what it was asked to run.

bats_load_library bats-support
bats_load_library bats-assert

ROOT="$BATS_TEST_DIRNAME/.."
ADMIN_RUNNER="$BATS_FILE_TMPDIR/admin.sh"
USER_RUNNER="$BATS_FILE_TMPDIR/user.sh"
SANDBOX="$BATS_TEST_TMPDIR"
BIN="$SANDBOX/bin"
SUDO_LOG="$SANDBOX/sudo.log"
OSASCRIPT_LOG="$SANDBOX/osascript"
DSC_APPLY_LOG="$SANDBOX/dsc-apply"

# Renders runner template $1 to $2.
render() {
  chezmoi execute-template --source "$ROOT/home" --no-tty \
    --override-data '{"codeDir":"code","font":"CaskaydiaCove NF","fontpack":"CascadiaCode"}' \
    <"$ROOT/home/.chezmoiscripts/darwin/$1" >"$2"
}

# Rendering is the slow part, and every test runs the same output.
setup_file() {
  command -v chezmoi >/dev/null 2>&1 || skip 'chezmoi not available'
  if ! command -v perl >/dev/null 2>&1 || ! command -v script >/dev/null 2>&1; then
    skip "needs perl's setsid and script(1) to control the terminal"
  fi
  render run_onchange_after_70-dsc-admin.sh.tmpl "$ADMIN_RUNNER"
  render run_after_80-dsc-user.sh.tmpl "$USER_RUNNER"
}

make_sandbox() {
  mkdir -p "$BIN" "$SANDBOX/.local/bin"

  cat >"$BIN/sudo" <<'STUB'
#!/usr/bin/env bash
echo "args: $*" >>"$SUDO_LOG"
STUB
  # Logs each call. dsc is installed unless a test removes the marker, and
  # installing its pin puts the marker back.
  touch "$SANDBOX/dsc-installed"
  cat >"$BIN/mise" <<'STUB'
#!/usr/bin/env bash
echo "$*" >>"$HOME/mise.log"
# exec runs what follows `--`, as mise does once the tools are on PATH.
while [ $# -gt 0 ]; do
  if [ "$1" = exec ]; then
    shift 2
    exec "$@"
  fi
  shift
done
set -- $(tail -n 1 "$HOME/mise.log")
case "$*" in
  *' which dsc') [ -e "$HOME/dsc-installed" ] && echo /opt/dsc/dsc ;;
  *' install '*) touch "$HOME/dsc-installed" ;;
esac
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

@test "runs dsc-apply with administrator privileges without a terminal" {
  make_sandbox
  run_without_terminal

  run cat "$OSASCRIPT_LOG.script"
  assert_output --partial 'with administrator privileges'
  run head -n 2 "$OSASCRIPT_LOG.argv"
  assert_output "$SANDBOX/.local/bin/dsc-apply"$'\n'/opt/dsc/dsc
}

@test "runs dsc-apply in a clean environment without a terminal" {
  make_sandbox
  run_without_terminal

  run cat "$OSASCRIPT_LOG.script"
  assert_output --partial '"/usr/bin/env -i '
}

@test "merges dsc-apply's stderr into stdout without a terminal" {
  make_sandbox
  run_without_terminal

  run cat "$OSASCRIPT_LOG.script"
  assert_output --partial '" 2>&1"'
}

@test "names the command in the administrator dialog" {
  local tilde='~'
  make_sandbox
  run_without_terminal

  run tail -n 1 "$OSASCRIPT_LOG.argv"
  assert_output --partial "$tilde/.local/bin/dsc-apply --dsc /opt/dsc/dsc --document"
}

@test "leaves the prompt to sudo on a terminal" {
  make_sandbox
  run_on_terminal "$ADMIN_RUNNER"

  run sed 's/ [^ ]*$//' "$SUDO_LOG"
  assert_output "args: $SANDBOX/.local/bin/dsc-apply --dsc /opt/dsc/dsc --document"
}

@test "installs the dsc pin before sudo when mise has none" {
  make_sandbox
  rm "$SANDBOX/dsc-installed"
  run_on_terminal "$ADMIN_RUNNER"

  run sed 's/ [^ ]*$//' "$SUDO_LOG"
  assert_output "args: $SANDBOX/.local/bin/dsc-apply --dsc /opt/dsc/dsc --document"
}

@test "applies the user document without root" {
  make_sandbox
  run_on_terminal "$USER_RUNNER"

  run cat "$DSC_APPLY_LOG.documents"
  assert_output --partial 'securityContext: restricted'
}

@test "leaves the user document to the user runner" {
  make_sandbox
  run_on_terminal "$ADMIN_RUNNER"

  run cat "$DSC_APPLY_LOG.documents"
  refute_output --partial 'securityContext: restricted'
}
