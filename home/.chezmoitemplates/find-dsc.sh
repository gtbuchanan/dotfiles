# shellcheck shell=bash
# Prints the real dsc executable rather than mise's shim, since dsc finds its
# resources in its own directory. A host that lacks it gets its pin from
# ~/.config/mise/conf.d/dsc.toml first: nothing else installs it before a
# runner needs it. Naming the tool makes mise check the whole lockfile, which
# costs seconds, so an installed dsc skips that.
find_dsc() {
  mise -C "$HOME" which dsc 2>/dev/null && return
  mise -C "$HOME" install github:PowerShell/DSC >&2
  mise -C "$HOME" which dsc
}
