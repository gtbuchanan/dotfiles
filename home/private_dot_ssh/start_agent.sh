#!/data/data/com.termux/files/usr/bin/sh
# Overrides start_agent() so a new ssh-agent is seeded from the Bitwarden vault
# instead of on-disk keys. Termux's $PREFIX/libexec/source-ssh-agent.sh sources
# this file, when present, for exactly that; see
# docs/ssh.md#bitwarden-backed-keys-on-android for what runs it.
#
# Sourced by sh, so it must stay POSIX -- no bashisms.

start_agent() {
  ssh-agent -a "$1" >/dev/null

  # By path: this runs at login, before PATH is certain to hold ~/.local/bin.
  # Falls back to stock behavior so a locked or unreachable vault degrades to
  # on-disk keys rather than breaking ssh outright.
  "$HOME/.local/bin/ssh-agent-seed" || ssh-add
}
