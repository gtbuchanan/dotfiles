#!/usr/bin/env bats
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

bats_load_library bats-support
bats_load_library bats-assert

ROOT="$BATS_TEST_DIRNAME/.."
USER_RUNNER="$BATS_FILE_TMPDIR/run_after_zz-dsc-user.sh"
SANDBOX="$BATS_TEST_TMPDIR"
DSC_APPLY_LOG="$SANDBOX/dsc-apply"

# Rendering is the slow part, and every test runs the same output.
setup_file() {
  command -v chezmoi >/dev/null 2>&1 || skip 'chezmoi not available'
  chezmoi execute-template --source "$ROOT/home" --no-tty \
    --override-data '{"font":"CaskaydiaCove NF","fontpack":"CascadiaCode","hosttype":"personal"}' \
    <"$ROOT/home/.chezmoiscripts/android/run_after_zz-dsc-user.sh.tmpl" \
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
case "$*" in
  *' which dsc') [ -e "$HOME/dsc-installed" ] && echo /opt/dsc/dsc ;;
  *' install '*) touch "$HOME/dsc-installed" ;;
esac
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
  chmod +x "$SANDBOX/bin/mise" "$SANDBOX/.local/bin/dsc-apply"
}

run_user_runner() {
  HOME="$SANDBOX" PATH="$SANDBOX/bin:$PATH" DSC_APPLY_LOG="$DSC_APPLY_LOG" \
    bash "$USER_RUNNER" </dev/null >/dev/null 2>&1
}

@test "applies the user document" {
  make_sandbox
  run_user_runner

  run cat "$DSC_APPLY_LOG.documents"
  assert_output --partial 'securityContext: restricted'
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
