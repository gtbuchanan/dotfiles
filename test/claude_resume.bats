#!/usr/bin/env bats
#
# Tests for ccr, the bash half of the resume shortcut: it asks pane-session
# which conversation belongs to this pane and hands the id to `claude --resume`,
# falling back to `--continue` when the pane has no record.
#
# The pair is what makes the SessionStart hook useful. `ccc` starts a new
# session, `claude --continue` takes the newest one in the directory, and only
# `--resume <id>` reaches the conversation this pane was holding.
#
# Rendered with `chezmoi execute-template` rather than `chezmoi cat`:
# .bash_aliases is unmanaged on Windows, so `cat` would
# skip the suite on the platform where psmux runs. execute-template consults no
# .chezmoiignore, so the same assertions run everywhere chezmoi is installed.
#
# Nothing real is reached. PATH leads to a stub pane-session, which answers only
# the lookup ccr makes, and a `claude` stub that records the argv it was handed
# -- which is the whole claim these tests make. TMUX_PANE is cleared, so a real
# pane-session further along PATH has no pane to answer for.

bats_load_library bats-support
bats_load_library bats-assert

ROOT="$BATS_TEST_DIRNAME/.."
RENDERED="$BATS_FILE_TMPDIR/bash_aliases"
BIN="$BATS_TEST_TMPDIR/bin"
LOG="$BATS_TEST_TMPDIR/claude-argv"
SESSION_ID='11111111-2222-3333-4444-555555555555'

# Rendering is the slow part, and every test sources the same output.
setup_file() {
  command -v chezmoi >/dev/null 2>&1 || skip 'chezmoi not available'
  chezmoi execute-template --source "$ROOT/home" --no-tty \
    <"$ROOT/home/dot_bash_aliases.tmpl" >"$RENDERED"
}

make_sandbox() {
  mkdir -p "$BIN"

  # Records the argv `ccr` builds, one argument per line, and nothing else.
  cat >"$BIN/claude" <<'STUB'
#!/usr/bin/env bash
printf '%s\n' "$@" >"$CLAUDE_ARGV_LOG"
STUB

  # ccr clears the screen the way ccc does; a no-op keeps the escape sequence
  # out of the suite's output.
  cat >"$BIN/clear" <<'STUB'
#!/usr/bin/env bash
exit 0
STUB

  chmod +x "$BIN/claude" "$BIN/clear"
}

# Stands in for the recorded pane, printing $1 as the session id it resolves to
# when asked the way ccr asks.
stub_pane_session() {
  cat >"$BIN/pane-session" <<STUB
#!/usr/bin/env bash
[ "\$*" = 'claude --resolve' ] && printf '%s' '$1'
STUB
  chmod +x "$BIN/pane-session"
}

# Runs ccr with the sandbox as HOME, and prints the argv claude received.
run_ccr() {
  HOME="$BATS_TEST_TMPDIR" PATH="$BIN:$PATH" TMUX_PANE='' \
    CLAUDE_ARGV_LOG="$LOG" bash -c ". '$RENDERED'; ccr $*" >/dev/null 2>&1
  cat "$LOG"
}

@test "a recorded pane resumes its own session" {
  make_sandbox
  stub_pane_session "$SESSION_ID"

  run run_ccr
  assert_output "$(printf '%s\n' --resume "$SESSION_ID")"
}

@test "a pane with no record continues the newest session" {
  make_sandbox
  stub_pane_session ''

  run run_ccr
  assert_output '--continue'
}

@test "extra arguments reach claude" {
  make_sandbox
  stub_pane_session "$SESSION_ID"

  run run_ccr --model opus
  assert_output "$(printf '%s\n' --resume "$SESSION_ID" --model opus)"
}

@test "a missing pane-session still starts claude" {
  make_sandbox

  run run_ccr
  assert_output '--continue'
}
