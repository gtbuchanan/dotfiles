#!/usr/bin/env bats
#
# Tests for the Termux DSC runner
# (home/.chezmoiscripts/android/run_after_80-dsc-user.sh.tmpl).
# Termux has no root, and everything it configures is the user's own, so the
# runner applies the user document alone and without elevation.
#
# Rendered with `chezmoi execute-template`, which consults no .chezmoiignore,
# so the suite runs off Termux too. A shard for the host's OS may read the host
# type, the font names and the code directory, which CI has no chezmoi config
# to supply, so the render supplies them.
# Nothing real is reached: HOME points at a
# sandbox, and stubs stand in for mise and dsc-apply.

bats_load_library bats-support
bats_load_library bats-assert

ROOT="$BATS_TEST_DIRNAME/.."
USER_RUNNER="$BATS_FILE_TMPDIR/run_after_80-dsc-user.sh"
SANDBOX="$BATS_TEST_TMPDIR"
DSC_APPLY_LOG="$SANDBOX/dsc-apply"

# Rendering is the slow part, and every test runs the same output.
setup_file() {
  command -v chezmoi >/dev/null 2>&1 || skip 'chezmoi not available'
  chezmoi execute-template --source "$ROOT/home" --no-tty \
    --override-data '{"codeDir":"code","font":"CaskaydiaCove NF","fontpack":"CascadiaCode","hosttype":"personal"}' \
    <"$ROOT/home/.chezmoiscripts/android/run_after_80-dsc-user.sh.tmpl" \
    >"$USER_RUNNER"
}

make_sandbox() {
  mkdir -p "$SANDBOX/bin" "$SANDBOX/.local/bin"

  # Logs each call. dsc is installed unless a test removes the marker, and
  # installing its pin puts the marker back.
  touch "$SANDBOX/dsc-installed"
  cat >"$SANDBOX/bin/mise" <<'STUB'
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
  # Logs its arguments and PATH, one entry a line, and keeps a copy of the
  # document it's handed, since the runner deletes its temporary files.
  cat >"$SANDBOX/.local/bin/dsc-apply" <<'STUB'
#!/usr/bin/env bash
printf '%s\n' "$@" >"$DSC_APPLY_LOG.argv"
tr ':' '\n' <<<"$PATH" >"$DSC_APPLY_LOG.path"
while [ $# -gt 0 ]; do
  [ "$1" = --document ] && cat "$2" >>"$DSC_APPLY_LOG.documents"
  shift
done
STUB
  chmod +x "$SANDBOX/bin/mise" "$SANDBOX/.local/bin/dsc-apply"
}

# Runs the rendered runner. $1 is its MISE_DATA_DIR, mise's default when
# empty, since CI sets one; $2 is the PATH after the stubs, the suite's own
# when empty.
run_user_runner() {
  HOME="$SANDBOX" PATH="$SANDBOX/bin:${2:-$PATH}" DSC_APPLY_LOG="$DSC_APPLY_LOG" \
    env -u MISE_DATA_DIR ${1:+MISE_DATA_DIR="$1"} \
    bash "$USER_RUNNER" </dev/null >/dev/null 2>&1
}

@test "applies the user document" {
  make_sandbox
  run_user_runner

  run cat "$DSC_APPLY_LOG.documents"
  assert_output --partial 'securityContext: restricted'
}

@test "starts dsc-apply through mise exec" {
  make_sandbox
  run_user_runner

  run grep -c -- " exec -- $SANDBOX/.local/bin/dsc-apply " "$SANDBOX/mise.log"
  assert_output 1
}

@test "hands dsc-apply the real dsc" {
  make_sandbox
  run_user_runner

  run head -n 2 "$DSC_APPLY_LOG.argv"
  assert_output $'--dsc\n/opt/dsc/dsc'
}

@test "installs the dsc pin when mise has none" {
  make_sandbox
  rm "$SANDBOX/dsc-installed"
  run_user_runner

  run head -n 2 "$DSC_APPLY_LOG.argv"
  assert_output $'--dsc\n/opt/dsc/dsc'
}

@test "leaves an installed dsc to mise" {
  make_sandbox
  run_user_runner

  run grep -c ' install ' "$SANDBOX/mise.log"
  assert_output 0
}

# A shell started before mise installed a tool has none of its paths, and the
# shims directory reaches PATH only through a login shell that found it.
@test "puts mise's shims on dsc-apply's PATH" {
  make_sandbox
  run_user_runner

  run grep -cxF "$SANDBOX/.local/share/mise/shims" "$DSC_APPLY_LOG.path"
  assert_output 1
}

@test "puts the shims of mise's own data directory on dsc-apply's PATH" {
  make_sandbox
  run_user_runner "$SANDBOX/mise-data"

  run grep -cxF "$SANDBOX/mise-data/shims" "$DSC_APPLY_LOG.path"
  assert_output 1
}

# Activated tool paths come first, so an installed tool runs without a shim.
@test "puts mise's shims after the inherited PATH" {
  make_sandbox
  run_user_runner

  run tail -n 1 "$DSC_APPLY_LOG.path"
  assert_output "$SANDBOX/.local/share/mise/shims"
}

@test "leaves mise's shims on PATH once when already there" {
  make_sandbox
  run_user_runner '' "$SANDBOX/.local/share/mise/shims:$PATH"

  run grep -cxF "$SANDBOX/.local/share/mise/shims" "$DSC_APPLY_LOG.path"
  assert_output 1
}
