# hass-cli

Termux and Windows wrapper that runs [hass-cli](https://github.com/home-assistant-ecosystem/home-assistant-cli) with its server and token in its environment and nowhere else. hass-cli reads `HASS_SERVER` and `HASS_TOKEN` on every run and has no config file or secret hook, so something has to supply them. On any other target this binary exits 1.

## Credential handoff and failure behavior

The wrapper resolves the `hass` vault profile in its own process, and sets the two variables on the child. On Termux it `exec`s mise's shim, so no parent outlives hass-cli holding the token. On Windows it runs the installed binary that `mise which hass-cli` names: the shim there dispatches by name through a PATH that leads with this wrapper, so it would start the wrapper again. Windows has no `exec`, so it waits and exits with hass-cli's code, claiming Ctrl+C so the prompt doesn't come back while hass-cli is still writing. The token never appears in argv.

It runs only because someone ran hass-cli, so it may prompt to unlock the vault on a cold cache. A failure belongs to hass-cli alone: the wrapper exits non-zero and points at `vault hass check`. A hass-cli mise hasn't installed exits 127 with a `mise install` hint. `HASS_VAULT_INSTANCE` picks the Home Assistant instance. The vault item layout, the `https://` requirement and per-instance caching belong to the vault crate.

## Why a wrapper on PATH

Agents, scripts and non-interactive shells never load a shell function, so only an executable reaches every caller. PATH puts `~/.local/bin/wrappers` ahead of mise's shims so this binary wins the name. On Windows one `.exe` serves cmd, PowerShell and Git Bash alike, and starts hass-cli directly, so no shell parses its arguments a second time. The ordering and the sealed credential cache are covered in [`docs/home-assistant.md`](https://github.com/gtbuchanan/dotfiles/blob/main/docs/home-assistant.md).

## Testing without the vault

The integration tests cover the one path that never reaches the vault: hass-cli not installed, exit 127, on both platforms, and on Windows the `mise which` it asked. The environment the wrapper builds and the reading of `mise which` are tested in the library, since any other run would read the real store.
