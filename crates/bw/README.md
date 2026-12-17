# bw

The wrapper around the Bitwarden CLI on Termux and Windows. It runs the real `bw` with the cached session in its environment and nowhere else, so a caller reads the vault without carrying `BW_SESSION`. chezmoi's `bitwarden` template functions run `bw` by name and reach it the same way, since `~/.local/bin/wrappers` sits ahead of the CLI on PATH. See [`docs/bitwarden.md`](https://github.com/gtbuchanan/dotfiles/blob/main/docs/bitwarden.md) for how readers use it.

| Platform | Real `bw`                                                                                | Cache sealed under        | Unlock                                 |
| -------- | ---------------------------------------------------------------------------------------- | ------------------------- | -------------------------------------- |
| Termux   | `$PNPM_HOME/bin/bw` (default `~/.local/share/pnpm`), `exec`ed                            | Android hardware keystore | `termux-dialog` master-password prompt |
| Windows  | `%LOCALAPPDATA%\Programs\Bitwarden CLI\bw.exe`, the standalone build, run and waited for | DPAPI                     | the desktop app's Windows Hello prompt |

Windows runs the standalone build because pnpm's `bw` is a batch shim, and cmd parses its arguments again. With no `exec`, the wrapper waits on `bw` and exits with its code, claiming Ctrl+C so the prompt doesn't return while `bw` is still writing. Other Unix targets build it, but they have no store, so a call that needs the session fails there.

## Session handling per subcommand

Only subcommands that decrypt the vault fetch the session, since each fetch can cost a prompt. `completion`, `config`, `encode`, `generate`, `help`, `lock`, `login`, `logout`, `status`, `unlock` and `update` pass through. Every other subcommand gets the session, so one added upstream works instead of failing locked. A caller that already holds a session, in `BW_SESSION` or as `--session`, keeps it and pays no second prompt.

When the vault does not unlock, the wrapper exits 1 without running `bw`.

## The `bw session` subcommand

The CLI has no `session` subcommand; the wrapper owns it.

| Command             | Does                                                                                                |
| ------------------- | --------------------------------------------------------------------------------------------------- |
| `bw session key`    | Prints the session key, for a caller running `bw` several times                                     |
| `bw session check`  | Reports whether the cached session still unlocks the vault                                          |
| `bw session status` | Shows the vault state, whether the store's key exists, and the cache's remaining window, unprompted |
| `bw session lock`   | Locks the vault and drops the cache                                                                 |
| `bw session reset`  | Locks, then deletes the store's key, so no surviving cache opens                                    |

A bare `bw session` prints usage and exits 2 rather than defaulting to `key`, so the key never reaches a terminal by accident.

## Session cache and its store binding

`bw unlock` hands back the key that decrypts vault items and the CLI never stores it. The wrapper keeps it in `$XDG_STATE_HOME/vault/bw-session` (default `~/.local/state`), sealed under the platform store's key as the vault crate seals a resolved credential. The module docs in `src/session.rs` carry the full scheme.

On Termux the key is derived from a signature made inside the hardware keystore, so the cache is inert off the device, and every read asks for a fingerprint through `termux-fingerprint`. The idle window defaults to 30 days, because `bw` has no vault timeout of its own and a lapse means the master password again; a short window would ask for it so often that the fingerprint gates almost nothing. The password reaches `bw` through its environment, never the command line.

On Windows the key is 32 random bytes in `kek.dpapi`, protected by DPAPI for the user. DPAPI unseals for any process running as that user, with no gate like the fingerprint, so the idle window is what bounds exposure, and it defaults to four hours. A cold or lapsed cache costs a Windows Hello prompt through the desktop app, not a password.

The keystore alias, the key file and the context are stable identifiers. Changing any of them orphans the key and makes every cached session unreadable.

## Environment variables

| Variable                  | Effect                                                                                                    |
| ------------------------- | --------------------------------------------------------------------------------------------------------- |
| `BW_SESSION_IDLE_TIMEOUT` | Idle window in seconds, replacing the platform default                                                    |
| `BW_SESSION_KEY_VALIDITY` | Termux: seconds the keystore key stays usable after a device unlock; applies only when the key is created |
| `BW_SESSION_NO_BIOMETRIC` | Termux: skips the fingerprint, for a device with none enrolled; without it the gate fails closed          |
| `LOCALAPPDATA`            | Windows: locates the real `bw`                                                                            |
| `PNPM_HOME`               | Termux: locates the real `bw`                                                                             |
| `XDG_STATE_HOME`          | Locates the cache                                                                                         |

## Failure modes

On Termux, the fingerprint and master-password dialogs need the Termux:API app and package; without them the wrapper fails with a hint to install `termux-api`. A keystore that cannot sign fails before the master password is requested, so no password is spent on a session that cannot be cached. On Windows, a missing standalone build exits 127 with a hint to run `chezmoi apply`. On both, a cache that will not open is discarded and the vault is unlocked again.

## Testing the wrapper without a store

`tests/wrapper.rs` runs the built binary only on paths that never reach the store, against a native stub `bw` that records its arguments and the session it saw. On Termux, Termux:API stubs fail the run if one is reached. The unlocking paths are tested in the library against a fake store.
