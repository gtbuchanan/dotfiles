# bw

Termux's wrapper around the Bitwarden CLI. It runs the real `bw` with the cached session in its environment and nowhere else, so a caller reads the vault without carrying `BW_SESSION`. chezmoi's `bitwarden` template functions run `bw` by name and reach it the same way. `~/.local/bin/wrappers` sits ahead of the pnpm global on PATH, and the wrapper execs `$PNPM_HOME/bin/bw` (default `~/.local/share/pnpm`). It builds on any unix target but only Android has a keystore, so elsewhere a call that needs the session fails at the keystore. Windows prints an error and exits 1; its session cache is `bw-session-windows.ps1`. See [`docs/bitwarden.md`](https://github.com/gtbuchanan/dotfiles/blob/main/docs/bitwarden.md) for how readers use it.

## Session handling per subcommand

Only subcommands that decrypt the vault fetch the session, since each fetch costs a fingerprint. `completion`, `config`, `encode`, `generate`, `help`, `lock`, `login`, `logout`, `status`, `unlock` and `update` pass through. Every other subcommand gets the session, so one added upstream works instead of failing locked. A caller that already holds a session, in `BW_SESSION` or as `--session`, keeps it and pays no second prompt.

When the vault does not unlock, the wrapper exits 1 without running `bw`.

## The `bw session` subcommand

The CLI has no `session` subcommand; the wrapper owns it.

| Command             | Does                                                                                                          |
| ------------------- | ------------------------------------------------------------------------------------------------------------- |
| `bw session key`    | Prints the session key, for a caller running `bw` several times                                               |
| `bw session check`  | Reports whether the cached session still unlocks the vault                                                    |
| `bw session status` | Shows the vault state, whether the hardware key exists, and the cache's remaining window, with no fingerprint |
| `bw session lock`   | Locks the vault and drops the cache                                                                           |
| `bw session reset`  | Locks, then deletes the hardware key, so no surviving cache opens                                             |

A bare `bw session` prints usage and exits 2 rather than defaulting to `key`, so the key never reaches a terminal by accident.

## Session cache and its keystore binding

`bw unlock` hands back the key that decrypts vault items and the CLI never stores it. The wrapper keeps it in `$XDG_STATE_HOME/vault/bw-session` (default `~/.local/state`), sealed under a key-encryption key derived from a signature made inside the Android hardware keystore, so the cache is inert off the device. Every read asks for a fingerprint through `termux-fingerprint`. The module docs in `src/session.rs` carry the full scheme.

The idle window slides and defaults to 30 days, because `bw` has no vault timeout of its own and a lapse destroys the session: the vault locks for real and the master password is needed again. A short window would ask for the password so often that the fingerprint gates almost nothing. A cold or lapsed cache raises a `termux-dialog` master-password prompt; the password reaches `bw` through its environment, never the command line.

The keystore alias and context are stable identifiers. Changing either orphans the key and makes every cached session unreadable.

## Environment variables

| Variable                  | Effect                                                                                            |
| ------------------------- | ------------------------------------------------------------------------------------------------- |
| `BW_SESSION_IDLE_TIMEOUT` | Idle window in seconds, replacing the 30 days                                                     |
| `BW_SESSION_KEY_VALIDITY` | Seconds the keystore key stays usable after a device unlock; applies only when the key is created |
| `BW_SESSION_NO_BIOMETRIC` | Skips the fingerprint, for a device with none enrolled; without it the gate fails closed          |
| `PNPM_HOME`               | Locates the real `bw`                                                                             |
| `XDG_STATE_HOME`          | Locates the cache                                                                                 |

## Failure modes

The fingerprint and master-password dialogs need the Termux:API app and package; without them the wrapper fails with a hint to install `termux-api`. A keystore that cannot sign fails before the master password is requested, so no password is spent on a session that cannot be cached. A cache that will not open is discarded and the vault is unlocked again.

## Testing the wrapper without a keystore

`tests/wrapper.rs` runs the built binary only on paths that never reach the keystore, with Termux:API stubs that record any call and fail the run if one is reached. The unlocking paths are tested in the library against a fake store.
