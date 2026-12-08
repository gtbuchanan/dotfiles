# Bitwarden

Personal hosts keep their secrets in Bitwarden and reach the vault through its
CLI, `bw`. This covers the access every reader shares: the wrapper that hands
`bw` a session, the cache that session comes from, and the rules the readers
follow. What each reader does with an item lives with the reader: SSH
passwords and agent keys in [`ssh.md`](ssh.md), the age identity in
[`sops.md`](sops.md), the Home Assistant token in
[`home-assistant.md`](home-assistant.md), the Grafana token in
[`loki.md`](loki.md).

Windows still keeps its session cache in `bw-session-windows.ps1`, described in
[`ssh.md`](ssh.md#bitwarden-session-cache-on-windows).

## File Map

| File                                                                                        | Role                                                                         |
| ------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------- |
| [`home/dot_local/bin/wrappers/executable_bw`](../home/dot_local/bin/wrappers/executable_bw) | Termux: runs `bw` with the cached session, and serves the cache as `session` |
| [`home/dot_local/lib/bw-session-termux.sh`](../home/dot_local/lib/bw-session-termux.sh)     | Termux: the session cache, bound to the Android hardware keystore            |
| [`home/dot_local/lib/bw-vault-termux.sh`](../home/dot_local/lib/bw-vault-termux.sh)         | Termux: how readers take one session, scope it to `bw`, and search           |
| [`home/dot_local/lib/vault-cache-termux.sh`](../home/dot_local/lib/vault-cache-termux.sh)   | Termux: a keystore-sealed cache for readers that keep what they resolved     |
| [`crates/command-guard/src/vault.rs`](../crates/command-guard/src/vault.rs)                 | Refuses agents the commands that print a session or vault contents           |
| [`test/bw_wrapper_termux_test.sh`](../test/bw_wrapper_termux_test.sh)                       | shUnit2 suite for the wrapper, against a stub cache                          |

## CLI Wrapper on Termux

`~/.local/bin/wrappers/bw` runs the CLI with the cached session in its
environment and nowhere else, so a caller can read the vault without carrying
`BW_SESSION`. chezmoi's `bitwarden` template functions run `bw` by name and
reach it the same way. `wrappers/` sits ahead of the pnpm global on PATH, as
for `hass-cli`.

Only subcommands that decrypt the vault fetch the session, since each fetch
costs a fingerprint: `bw status`, `bw lock`, `bw login` and the like pass
through without one. A caller that already holds a session, in `BW_SESSION` or
as `--session`, keeps it and pays no second prompt.

## Session Cache on Termux

`bw` never persists the key that decrypts vault items: `bw unlock` hands it
back and expects the caller to carry it. The cache keeps it between calls,
wrapped under a key-encryption key derived from a signature made inside the
Android hardware keystore, so it is inert off this device. Every read needs a
fingerprint, and an idle window bound into the ciphertext locks the vault for
real once it lapses, after which the master password is needed again. The
library's header has the full scheme and the trade-offs behind its long
window.

## Session Subcommand

The wrapper manages the cache as `bw session`, a subcommand the CLI itself does
not have:

| Command             | Does                                                                 |
| ------------------- | -------------------------------------------------------------------- |
| `bw session key`    | Prints the session key, for a caller running bw several times        |
| `bw session check`  | Reports whether the cached session still unlocks the vault           |
| `bw session status` | Shows the vault's state and the time left on the cache               |
| `bw session lock`   | Locks the vault and drops the cache                                  |
| `bw session reset`  | Locks, then deletes the hardware key, so no surviving cache decrypts |

A bare `bw session` prints usage rather than defaulting to `key`, so the key
never reaches a terminal by accident.

## Rules for Vault Readers

- **Take one session per run.** A reader making several `bw` calls takes
  `bw session key` once and passes it in `BW_SESSION` to each, rather than
  letting the wrapper fetch, and prompt for, one per call.
- **Never export it.** The session stays in the reader's process and the `bw`
  calls it makes. In a shell's environment it reaches every child, agent
  sessions included, and the wrapper stands aside for it.
- **Sync before searching.** The CLI serves a local copy of the vault and
  refreshes it only on an explicit sync, so a rotated item stays invisible
  until something syncs. A failed sync is not fatal; the local copy still
  answers offline.
- **Narrow the search and refuse ambiguity.** `bw` matches names and URIs
  loosely, so a search is a prefilter. Readers narrow the hits to items that
  carry what they need, and refuse rather than guess between two that do.

On Termux, `bw-vault-termux.sh` takes the session once, hands it to each `bw`
call without exporting it, and syncs before every search. Narrowing the
results is left to each reader, since only the reader knows what an item must
carry.

## Agent Guard

Agents never run a command whose output is a credential, and
`deny-unsafe-commands` refuses them before the process starts: `bw session key`
and a bare `bw session`, and the `bw` subcommands that print vault contents
(`create`, `edit`, `export`, `get`, `list`, `login`, `receive`, `serve`,
`unlock`). The cache commands,
`check`, `status`, `lock` and `reset`, report shape rather than value and stay
allowed.
