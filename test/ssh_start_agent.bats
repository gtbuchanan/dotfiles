#!/usr/bin/env bats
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

bats_load_library bats-support
bats_load_library bats-assert

HOOK="$BATS_TEST_DIRNAME/../home/private_dot_ssh/start_agent.sh"
SANDBOX="$BATS_TEST_TMPDIR"

make_sandbox() {
  local sh
  sh=$(command -v sh)
  mkdir -p "$SANDBOX/bin" "$SANDBOX/home/.local/bin"

  cat >"$SANDBOX/home/.local/bin/ssh-agent-seed" <<STUB
#!$sh
printf 'ssh-agent-seed %s\n' "\$*" >>"$SANDBOX/calls"
[ -z "\${STUB_SEED_FAILS:-}" ]
STUB

  for stub in ssh-agent ssh-add; do
    cat >"$SANDBOX/bin/$stub" <<STUB
#!$sh
printf '$stub %s\n' "\$*" >>"$SANDBOX/calls"
STUB
  done

  chmod +x "$SANDBOX/bin/"* "$SANDBOX/home/.local/bin/ssh-agent-seed"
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

@test "seeds a new agent from the vault" {
  make_sandbox
  start_agent_in_sandbox

  run cat "$SANDBOX/calls"
  assert_output "ssh-agent -a $SANDBOX/agent.socket
ssh-agent-seed "
}

@test "falls back to ssh-add when seeding fails" {
  make_sandbox
  STUB_SEED_FAILS=1 start_agent_in_sandbox

  run tail -n 1 "$SANDBOX/calls"
  assert_output 'ssh-add '
}

@test "falls back to ssh-add without the seeder" {
  make_sandbox
  rm "$SANDBOX/home/.local/bin/ssh-agent-seed"

  start_agent_in_sandbox

  run tail -n 1 "$SANDBOX/calls"
  assert_output 'ssh-add '
}

@test "bare ssh-add seeds from the vault" {
  make_sandbox
  ssh_add_in_sandbox

  run cat "$SANDBOX/calls"
  assert_output 'ssh-agent-seed '
}

@test "bare ssh-add falls back to ssh-add when seeding fails" {
  make_sandbox
  STUB_SEED_FAILS=1 ssh_add_in_sandbox

  run cat "$SANDBOX/calls"
  assert_output "$(printf 'ssh-agent-seed \nssh-add ')"
}

@test "ssh-add with arguments skips the seeder" {
  make_sandbox
  ssh_add_in_sandbox -L

  run cat "$SANDBOX/calls"
  assert_output 'ssh-add -L'
}
