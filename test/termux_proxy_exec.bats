#!/usr/bin/env bats
#
# Tests for the Termux proxy launcher (home/dot_local/lib/executable_termux-proxy-exec),
# which runs a mise tool with the proxy environment set. What is asserted is
# which binary it runs: the tool on PATH after ~/.local/bin/wrappers, else the
# one `mise which` names. HOME and PATH point at a sandbox:
#   home/.local/bin/wrappers/tool   the wrapper a link would be; records "wrapper"
#   install/tool                    the real tool; records "install"
#   bin/mise                        prints mise/tool for `mise which`
#   mise/tool                       the tool mise names; records "mise"
#   home/.local/share/mise/shims/tool   mise's shim; records "shim"

bats_require_minimum_version 1.5.0
bats_load_library bats-support
bats_load_library bats-assert

SCRIPT="$BATS_TEST_DIRNAME/../home/dot_local/lib/executable_termux-proxy-exec"
SANDBOX="$BATS_TEST_TMPDIR"
SH=$(command -v sh)

# Writes a stub at $1 that records its label $2 and its arguments.
stub_tool() {
  mkdir -p "$(dirname "$1")"
  cat >"$1" <<STUB
#!$SH
printf '%s %s\n' "$2" "\$*" >>"$SANDBOX/calls"
STUB
  chmod +x "$1"
}

make_sandbox() {
  stub_tool "$SANDBOX/home/.local/bin/wrappers/tool" wrapper
  stub_tool "$SANDBOX/install/tool" install
  stub_tool "$SANDBOX/mise/tool" mise
  stub_tool "$SANDBOX/home/.local/share/mise/shims/tool" shim
  mkdir -p "$SANDBOX/bin"
  cat >"$SANDBOX/bin/mise" <<STUB
#!$SH
[ -x "$SANDBOX/mise/\$2" ] && printf '%s\n' "$SANDBOX/mise/\$2"
STUB
  chmod +x "$SANDBOX/bin/mise"
  # Under its deployed name, which it reads to tell a link from a direct run.
  mkdir -p "$SANDBOX/home/.local/lib"
  ln -s "$SCRIPT" "$SANDBOX/home/.local/lib/termux-proxy-exec"
}

# Runs the launcher as `termux-proxy-exec <args>` with PATH set to $1.
run_launcher() {
  local path=$1
  shift
  env -u MISE_DATA_DIR -u XDG_DATA_HOME HOME="$SANDBOX/home" PATH="$path" \
    "$SH" "$SANDBOX/home/.local/lib/termux-proxy-exec" "$@" 2>/dev/null
}

@test "runs the tool found on PATH" {
  make_sandbox
  run_launcher "$SANDBOX/install:$SANDBOX/bin" tool --version

  run cat "$SANDBOX/calls"
  assert_output 'install --version'
}

@test "skips the wrappers directory on PATH" {
  make_sandbox
  run_launcher "$SANDBOX/home/.local/bin/wrappers:$SANDBOX/install:$SANDBOX/bin" tool

  run cat "$SANDBOX/calls"
  assert_output 'install '
}

@test "asks mise rather than run its shim" {
  make_sandbox
  # The shim runs the tool through `mise x`, whose PATH leads with the
  # wrappers, so running it would start the wrapper again.
  run_launcher "$SANDBOX/home/.local/share/mise/shims:$SANDBOX/bin" tool

  run cat "$SANDBOX/calls"
  assert_output 'mise '
}

@test "exits 127 when nothing finds the tool" {
  make_sandbox
  run -127 run_launcher "$SANDBOX/bin" missing
}
