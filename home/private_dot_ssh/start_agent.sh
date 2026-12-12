#!/data/data/com.termux/files/usr/bin/sh
# Seeds ssh-agent from the Bitwarden vault instead of on-disk keys. Termux's
# $PREFIX/libexec/source-ssh-agent.sh sources this file; see
# docs/ssh.md#bitwarden-backed-keys-on-android.
#
# Sourced by sh, so it must stay POSIX -- no bashisms.

# Every call with arguments comes through the alias, which shellcheck can't see.
# shellcheck disable=SC2120
_seed_ssh_add() {
  if [ "$#" -eq 0 ]; then
    # By path: PATH may not hold ~/.local/bin yet at login.
    "$HOME/.local/bin/ssh-agent-seed" || command ssh-add
  else
    command ssh-add "$@"
  fi
}

# Also catches source-ssh-agent.sh's bare ssh-add for a running but empty
# agent, which has no hook. An alias because dash rejects `ssh-add` as a
# function name.
alias ssh-add=_seed_ssh_add

start_agent() {
  ssh-agent -a "$1" >/dev/null
  _seed_ssh_add
}
