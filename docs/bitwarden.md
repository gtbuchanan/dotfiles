# Bitwarden

Personal hosts keep their secrets in Bitwarden and reach the vault through its CLI, `bw`. This covers the access every reader shares: the wrapper that hands `bw` a session, the cache that session comes from, and the rules the readers follow. What each reader does with an item lives with the reader: SSH passwords and agent keys in [`ssh.md`](ssh.md), the age identity in [`sops.md`](sops.md), the Home Assistant token in [`home-assistant.md`](home-assistant.md), the Grafana token in [`loki.md`](loki.md).

Windows still keeps its session cache in `bw-session-windows.ps1`, described in [`ssh.md`](ssh.md#bitwarden-session-cache-on-windows).

## File Map

| File                                                                                                          | Role                                                                     |
| ------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------ |
| [`crates/bw/`](../crates/bw/README.md)                                                                        | Runs `bw` with the cached session, and serves the cache as `session`     |
| [`crates/command-guard/`](../crates/command-guard/README.md)                                                  | Refuses agents the commands that print a session or vault contents       |
| [`crates/vault/`](../crates/vault/README.md)                                                                  | How readers take one session, scope it to `bw`, search, and seal a cache |
| [`home/.chezmoitemplates/dsc/user/bitwarden-cli.yaml`](../home/.chezmoitemplates/dsc/user/bitwarden-cli.yaml) | Installs the CLI's standalone build on Windows                           |

## Rules for Vault Readers

- **Take one session per run.** A reader making several `bw` calls takes `bw session key` once and passes it in `BW_SESSION` to each, rather than letting the wrapper fetch, and prompt for, one per call.
- **Never export it.** The session stays in the reader's process and the `bw` calls it makes. In a shell's environment it reaches every child, agent sessions included, and the wrapper stands aside for it.

The `vault` crate's `Vault` takes the session once, syncs before every search, and leaves narrowing the results to each reader. The [`vault` README](../crates/vault/README.md#profiles-and-the-vault-items-they-search) has the search rules.

## Agent Guard

Agents never run a command whose output is a credential, and `deny-unsafe-commands` refuses them before the process starts. The [`command-guard` README](../crates/command-guard/README.md#what-the-guard-refuses) lists what it refuses.
