#!/usr/bin/env bash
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
#
#   mise run test:shunit2 [-- shUnit2 args, e.g. a test_* name filter]
#
# Built on the vendored shUnit2 (vendor/shunit2). Deliberately no `set -e` --
# errexit fights shUnit2.

cd "$(dirname "$0")/.." || exit 1

readonly SCRIPT="$PWD/home/dot_local/lib/executable_termux-proxy-exec"
SH=$(command -v sh)
readonly SH

# --- harness ----------------------------------------------------------------

stub_tool() {
  mkdir -p "$(dirname "$1")"
  cat >"$1" <<STUB
#!$SH
printf '%s %s\n' "$2" "\$*" >>"$SANDBOX/calls"
STUB
  chmod +x "$1"
}

setUp() {
  SANDBOX=$(mktemp -d)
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

tearDown() {
  rm -rf "$SANDBOX"
}

# Runs the launcher as `termux-proxy-exec <args>` with PATH set to $1.
run_launcher() {
  local path=$1
  shift
  env -u MISE_DATA_DIR -u XDG_DATA_HOME HOME="$SANDBOX/home" PATH="$path" "$SH" "$SANDBOX/home/.local/lib/termux-proxy-exec" "$@" 2>/dev/null
}

# --- tests ------------------------------------------------------------------

test_runs_the_tool_found_on_path() {
  run_launcher "$SANDBOX/install:$SANDBOX/bin" tool --version

  assertEquals 'install --version' "$(cat "$SANDBOX/calls")"
}

test_skips_the_wrappers_directory_on_path() {
  run_launcher "$SANDBOX/home/.local/bin/wrappers:$SANDBOX/install:$SANDBOX/bin" tool

  assertEquals 'install ' "$(cat "$SANDBOX/calls")"
}

test_asks_mise_rather_than_run_its_shim() {
  # The shim runs the tool through `mise x`, whose PATH leads with the
  # wrappers, so running it would start the wrapper again.
  run_launcher "$SANDBOX/home/.local/share/mise/shims:$SANDBOX/bin" tool

  assertEquals 'mise ' "$(cat "$SANDBOX/calls")"
}

test_exits_127_when_nothing_finds_the_tool() {
  run_launcher "$SANDBOX/bin" missing
  local status=$?

  assertEquals 127 "$status"
}

# shUnit2 takes over here: it discovers the test_* functions above and prints
# the run summary.
# shellcheck source=/dev/null
. ./vendor/shunit2
