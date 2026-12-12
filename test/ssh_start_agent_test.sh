#!/usr/bin/env bash
#
# Tests for the Termux ssh-agent start hook (home/private_dot_ssh/start_agent.sh),
# whose start_agent() starts the agent and seeds it from the Bitwarden vault
# through ~/.local/bin/ssh-agent-seed, falling back to a bare ssh-add. The
# seeding itself is crates/ssh-agent-seed's, and tested there.
#
# Each test sources the hook under `sh`, as Termux's source-ssh-agent.sh
# does, and calls start_agent with HOME and PATH pointed at a sandbox of
# stubs, each appending its name and arguments to calls:
#   home/.local/bin/ssh-agent-seed   fails when $STUB_SEED_FAILS is set
#   bin/ssh-agent, bin/ssh-add
#
#   mise run test:shunit2 [-- shUnit2 args, e.g. a test_* name filter]
#
# Built on the vendored shUnit2 (vendor/shunit2). Deliberately no `set -e` --
# errexit fights shUnit2.

cd "$(dirname "$0")/.." || exit 1

readonly ROOT="$PWD"
readonly HOOK="$ROOT/home/private_dot_ssh/start_agent.sh"

# --- harness ----------------------------------------------------------------

make_sandbox() {
  local sandbox sh
  sandbox=$(mktemp -d)
  sh=$(command -v sh)
  mkdir -p "$sandbox/bin" "$sandbox/home/.local/bin"

  cat >"$sandbox/home/.local/bin/ssh-agent-seed" <<STUB
#!$sh
printf 'ssh-agent-seed %s\n' "\$*" >>"$sandbox/calls"
[ -z "\${STUB_SEED_FAILS:-}" ]
STUB

  for stub in ssh-agent ssh-add; do
    cat >"$sandbox/bin/$stub" <<STUB
#!$sh
printf '$stub %s\n' "\$*" >>"$sandbox/calls"
STUB
  done

  chmod +x "$sandbox/bin/"* "$sandbox/home/.local/bin/ssh-agent-seed"
  printf '%s\n' "$sandbox"
}

start_agent_in_sandbox() {
  HOME="$SANDBOX/home" PATH="$SANDBOX/bin:$PATH" sh -c '
    . "$1"
    start_agent "$2"
  ' sh "$HOOK" "$SANDBOX/agent.socket"
}

ssh_add_in_sandbox() {
  HOME="$SANDBOX/home" PATH="$SANDBOX/bin:$PATH" sh -c '
    . "$1"
    shift
    ssh-add "$@"
  ' sh "$HOOK" "$@"
}

calls() { cat "$SANDBOX/calls" 2>/dev/null; }

setUp() {
  SANDBOX=$(make_sandbox)
}

tearDown() {
  rm -rf "$SANDBOX"
}

# --- tests ------------------------------------------------------------------

test_seeds_a_new_agent_from_the_vault() {
  start_agent_in_sandbox

  assertEquals "ssh-agent -a $SANDBOX/agent.socket
ssh-agent-seed " "$(calls)"
}

test_falls_back_to_ssh_add_when_seeding_fails() {
  STUB_SEED_FAILS=1 start_agent_in_sandbox

  assertEquals 'ssh-add ' "$(calls | tail -n 1)"
}

test_falls_back_to_ssh_add_without_the_seeder() {
  rm "$SANDBOX/home/.local/bin/ssh-agent-seed"

  start_agent_in_sandbox

  assertEquals 'ssh-add ' "$(calls | tail -n 1)"
}

test_bare_ssh_add_seeds_from_the_vault() {
  ssh_add_in_sandbox

  assertEquals 'ssh-agent-seed ' "$(calls)"
}

test_bare_ssh_add_falls_back_to_ssh_add_when_seeding_fails() {
  STUB_SEED_FAILS=1 ssh_add_in_sandbox

  assertEquals "$(printf 'ssh-agent-seed \nssh-add ')" "$(calls)"
}

test_ssh_add_with_arguments_skips_the_seeder() {
  ssh_add_in_sandbox -L

  assertEquals 'ssh-add -L' "$(calls)"
}

# shUnit2 takes over here: it discovers the test_* functions above and prints
# the run summary.
# shellcheck source=/dev/null
. ./vendor/shunit2
