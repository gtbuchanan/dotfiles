#!/usr/bin/env bats
#
# Tests for find_dsc (home/.chezmoitemplates/find-dsc.sh), which the POSIX DSC
# runners include to find the real dsc executable, installing its mise pin on
# a host that lacks it. Find-Dsc in find-dsc.ps1 is its PowerShell
# counterpart, covered by FindDsc.Tests.ps1.
#
# The partial is plain bash, so a child shell sources it as it stands rather
# than rendering it. A stub stands in for mise and logs each call: dsc is installed
# while the marker exists, and installing its pin creates the marker unless a
# case makes the install leave none.

bats_load_library bats-support
bats_load_library bats-assert
bats_require_minimum_version 1.5.0

ROOT="$BATS_TEST_DIRNAME/.."
SANDBOX="$BATS_TEST_TMPDIR"

setup() {
  mkdir -p "$SANDBOX/bin"
  cat >"$SANDBOX/bin/mise" <<'STUB'
#!/usr/bin/env bash
echo "$*" >>"$HOME/mise.log"
case "$*" in
  *' which dsc') [ -e "$HOME/dsc-installed" ] && echo /opt/dsc/dsc ;;
  *' install '*) [ -e "$HOME/install-fails" ] || touch "$HOME/dsc-installed" ;;
esac
STUB
  chmod +x "$SANDBOX/bin/mise"
}

# Sources the partial in a child shell and runs find_dsc there.
in_child_shell() {
  HOME="$SANDBOX" PATH="$SANDBOX/bin:$PATH" bash -c '. "$1" && find_dsc' _ \
    "$ROOT/home/.chezmoitemplates/find-dsc.sh"
}

@test "returns the installed dsc" {
  touch "$SANDBOX/dsc-installed"

  run in_child_shell
  assert_success
  assert_output /opt/dsc/dsc
}

@test "leaves an installed dsc to mise" {
  touch "$SANDBOX/dsc-installed"

  in_child_shell >/dev/null
  run grep -c ' install ' "$SANDBOX/mise.log"
  assert_output 0
}

@test "installs the dsc pin when mise has none" {
  run --separate-stderr in_child_shell
  assert_success
  assert_output /opt/dsc/dsc
}

@test "fails when the install leaves no dsc" {
  touch "$SANDBOX/install-fails"

  run in_child_shell
  assert_failure
}
