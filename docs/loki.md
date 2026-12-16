# Loki Log Queries

[`logcli`](https://grafana.com/docs/loki/latest/query/logcli/) queries the homelab's Loki from the terminal, so an agent session can read container logs without SSH. Wired up on **Termux, personal hosts**.

## File Map

| File                                                                                | Role                                                                                                                            |
| ----------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------- |
| [`crates/logcli/`](../crates/logcli/README.md)                                      | Supplies the address, the CA bundle and the token to logcli alone; `install:binaries` builds it                                 |
| [`crates/vault/`](../crates/vault/README.md)                                        | Resolves the address and the token from the vault and caches them sealed to the hardware keystore; `vault grafana` diagnoses it |
| [`home/dot_config/mise/conf.d/loki.toml`](../home/dot_config/mise/conf.d/loki.toml) | The `loki-logcli` pin                                                                                                           |

## Token Vault Item

A login item whose name matches `Grafana`, carrying the token in a hidden custom field named `Loki Token` and Grafana's base URL as its first URI. The wrapper appends the Loki proxy path to that URL. The address lives in the vault because this repository is public and the homelab's hostname is not. The [vault README](../crates/vault/README.md#profiles-and-the-vault-items-they-search) covers how the search selects the item, the `https://` requirement, and `GRAFANA_VAULT_ITEM`. Vault readers follow the [rules for vault readers](bitwarden.md#rules-for-vault-readers).

## Token Scope and Prompts

The wrapper resolves the address and the token in its own process through the vault crate's `grafana` profile, which caches them sealed to the Android hardware keystore, as it does for Home Assistant (see [the sealed cache](home-assistant.md#the-sealed-cache)). A query costs a fingerprint only on a cold cache. The idle window is a week and slides, so a session of queries pays once. The promtool wrapper reads the same cache. The [`logcli` README](../crates/logcli/README.md#arguments-the-wrapper-refuses-or-skips) covers how the token reaches logcli and which invocations skip the cache. `vault grafana refresh` is the answer to a token rotation; the [vault README](../crates/vault/README.md#usage) lists the commands.
