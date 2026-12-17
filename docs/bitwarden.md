# Bitwarden

Personal hosts keep their secrets in Bitwarden and reach the vault through its CLI, `bw`. This covers the access every reader shares: the wrapper that hands `bw` a session, the cache that session comes from, and the rules the readers follow. What each reader does with an item lives with the reader: SSH passwords and agent keys in [`ssh.md`](ssh.md), the age identity in [`sops.md`](sops.md), the Home Assistant token in [`home-assistant.md`](home-assistant.md), the Grafana token in [`loki.md`](loki.md).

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

## Session Cache on Windows

The `bw` wrapper caches the session on Windows as it does on Termux, sealed under the vault crate's DPAPI store with a four-hour sliding idle window. A cold or lapsed cache costs one unlock, and the [`bw` README](../crates/bw/README.md#session-cache-and-its-store-binding) covers the store binding.

The unlock is plain `bw unlock --raw`, which asks the Bitwarden desktop app for a Windows Hello unlock before it falls back to the master password. That needs "Allow browser integration" and Windows Hello unlock enabled in the desktop app. `--nointeraction` skips the desktop app as well as the password prompt, so the unlock runs without it and only the queries carry it.

DPAPI binds the key to the user rather than to their presence: any process running as the user can unseal the cache, with no prompt. It defends a copied cache file, a second account and offline disk access, and nothing against code already running as you, so the idle window is what bounds exposure. Termux's keystore can do better, and Windows' counterpart, `KeyCredentialManager`, keeps its key in the TPM, but it's the Windows Hello for Business API, and these hosts sign in with a convenience PIN on a domain-joined account with WHfB not deployed (`NgcSet: NO`, `AllowDomainPINLogon: 1`). It has no container to open. `KeyCredentialManager.IsSupportedAsync` returning true is misleading: it reports device capability, not account provisioning.

## Agent Guard

Agents never run a command whose output is a credential, and `deny-unsafe-commands` refuses them before the process starts. The [`command-guard` README](../crates/command-guard/README.md#what-the-guard-refuses) lists what it refuses.
