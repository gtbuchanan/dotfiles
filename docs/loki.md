# Loki Log Queries

[`logcli`](https://grafana.com/docs/loki/latest/query/logcli/) queries the
homelab's Loki from the terminal, so an agent session can read container logs
without SSH. Wired up on **Termux, personal hosts**.

## File Map

| File                                                                                                | Role                                                               |
| --------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------ |
| [`home/dot_claude/deny-unsafe-commands`](../home/dot_claude/deny-unsafe-commands)                   | Refuses an agent `logcli-vault credential`                         |
| [`home/dot_config/mise/conf.d/loki.toml`](../home/dot_config/mise/conf.d/loki.toml)                 | The `loki-logcli` pin                                              |
| [`home/dot_local/bin/executable_logcli-vault`](../home/dot_local/bin/executable_logcli-vault)       | Resolves the address and the token from the vault, and caches them |
| [`home/dot_local/bin/wrappers/executable_logcli`](../home/dot_local/bin/wrappers/executable_logcli) | Supplies the address, the CA bundle and the token to logcli alone  |
| [`home/dot_local/lib/bw-vault-termux.sh`](../home/dot_local/lib/bw-vault-termux.sh)                 | Vault session and sync-then-search, shared on Termux               |
| [`home/dot_local/lib/vault-cache-termux.sh`](../home/dot_local/lib/vault-cache-termux.sh)           | Keystore-sealed credential cache, shared on Termux                 |
| [`test/logcli_vault_test.sh`](../test/logcli_vault_test.sh)                                         | shUnit2 suite, Termux (`mise run test:shunit2`)                    |
| [`test/logcli_wrapper_test.sh`](../test/logcli_wrapper_test.sh)                                     | shUnit2 suite, every CI leg (`mise run test:shunit2`)              |

## Grafana Proxy Address

Loki has no route of its own. The wrapper points logcli at Grafana's data
source proxy for the provisioned `loki` uid, and Grafana authenticates the
request with a Viewer service-account token sent as a bearer credential.

The token is good only for that Grafana, so the wrapper overwrites any
`LOKI_ADDR` the caller exported and refuses `--addr`, which logcli would rank
above the environment. Either would otherwise send the token to whatever
address it named.

## Token Vault Item

A login item whose name matches `Grafana`, carrying the token in a hidden
custom field named `Loki Token` and Grafana's base URL as its first URI.
`logcli-vault` appends the proxy path to that URL. The address lives in the
vault because this repository is public and the homelab's hostname is not.
`logcli-vault` refuses a URI that is not `https://`. `LOGCLI_VAULT_ITEM`
searches another name.

The search is loose, so `logcli-vault` narrows its hits to items with a
non-empty `Loki Token` and refuses to guess between two. It takes the session
once per resolve and syncs before searching, following the
[rules for vault readers](bitwarden.md#rules-for-vault-readers).

## Token Scope and Prompts

The token reaches logcli as `LOKI_BEARER_TOKEN` in its environment, never in
argv, where any process listing shows it. The wrapper `exec`s logcli, so no
parent process outlives it holding the token.

`logcli-vault` caches the address and the token sealed to the Android hardware
keystore, as `hass-vault` does for Home Assistant (see
[the sealed cache](home-assistant.md#the-sealed-cache)). A query costs a
fingerprint only on a cold cache. The idle window slides, so a session of
queries pays once; `LOGCLI_VAULT_IDLE_TIMEOUT` overrides it. A bare `logcli`,
`help`, `--help` and `--version` never reach Loki, so they skip the cache and
the vault entirely.

## Token Cache Commands

| Command                | Does                                                                |
| ---------------------- | ------------------------------------------------------------------- |
| `logcli-vault check`   | Resolves, from the cache or the vault, and reports the token length |
| `logcli-vault status`  | Shows the time left on the cache, touching neither key nor vault    |
| `logcli-vault refresh` | Discards the cache and resolves again: the answer to a rotation     |
| `logcli-vault reset`   | Drops the cache and its hardware key                                |

`logcli-vault credential` prints the token for the wrapper to read, and
`deny-unsafe-commands` refuses it to agents. A bare `logcli-vault` prints usage
rather than defaulting to it.

## Android TLS and DNS

The pin installs the stock linux-arm64 Go build, which looks for CA roots
under `/etc`, where Android keeps none, and fails every request with an `x509`
error. The wrapper sets `SSL_CERT_FILE` to Termux's bundle unless the caller
already chose one.

DNS is the other half of that failure, and the wrapper leaves it alone. Finding
no `/etc/resolv.conf`, the Go resolver queries `localhost:53`, which answers
only while the Android Terminal app's VM is running its dnsmasq there; the
`chezmoi` entry in [`termux.toml`](../home/dot_config/mise/conf.d/termux.toml)
hits the same limit. With the VM up, the split-horizon name resolves.
