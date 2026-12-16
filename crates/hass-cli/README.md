# hass-cli

Termux wrapper that runs [hass-cli](https://github.com/home-assistant-ecosystem/home-assistant-cli) with its server and token in its environment and nowhere else. hass-cli reads `HASS_SERVER` and `HASS_TOKEN` on every run and has no config file or secret hook, so something has to supply them. Windows has separate wrappers outside this crate; on any non-Unix target this binary exits 1.

## Credential handoff and failure behavior

The wrapper resolves the `hass` vault profile in its own process, sets the two variables on the child, and `exec`s the mise shim. No parent outlives hass-cli holding the token, and the token never appears in argv.

It runs only because someone ran hass-cli, so it may prompt to unlock the vault on a cold cache. A failure belongs to hass-cli alone: the wrapper exits non-zero and points at `vault hass check`. A missing mise shim exits 127 with a `mise install` hint. `HASS_VAULT_INSTANCE` picks the Home Assistant instance. The vault item layout, the `https://` requirement and per-instance caching belong to the vault crate.

## Why a wrapper on PATH

Agents, scripts and non-interactive shells never load a shell function, so only an executable reaches every caller. PATH puts `~/.local/bin/wrappers` ahead of mise's shims so this binary wins the name. The ordering, the Windows counterparts and the sealed credential cache are covered in [`docs/home-assistant.md`](https://github.com/gtbuchanan/dotfiles/blob/main/docs/home-assistant.md).

## Testing without the vault

The integration test covers the one path that never reaches the vault (no shim, exit 127). The environment the wrapper builds is tested in the library, since any other run would read the real keystore.
