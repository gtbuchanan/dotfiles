# Loki Log Queries

[`logcli`](https://grafana.com/docs/loki/latest/query/logcli/) queries the
homelab's Loki from the terminal, so an agent session can read container logs
without SSH. Wired up on **Termux, personal hosts**.

## File Map

| File                                                                                | Role                                                                                                                            |
| ----------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------- |
| [`crates/logcli/`](../crates/logcli/)                                               | Supplies the address, the CA bundle and the token to logcli alone; `install:binaries` builds it                                 |
| [`crates/vault/`](../crates/vault/)                                                 | Resolves the address and the token from the vault and caches them sealed to the hardware keystore; `vault grafana` diagnoses it |
| [`home/dot_config/mise/conf.d/loki.toml`](../home/dot_config/mise/conf.d/loki.toml) | The `loki-logcli` pin                                                                                                           |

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
The wrapper appends the Loki proxy path to that URL. The address lives in the
vault because this repository is public and the homelab's hostname is not.
The vault crate refuses a URI that is not `https://`. `GRAFANA_VAULT_ITEM`
searches another name.

The search is loose, so the vault crate narrows its hits to items carrying
`Loki Token` and refuses to guess between two. It takes the session
once per resolve and syncs before searching, following the
[rules for vault readers](bitwarden.md#rules-for-vault-readers).

## Token Scope and Prompts

The token reaches logcli as `LOKI_BEARER_TOKEN` in its environment, never in
argv, where any process listing shows it. The wrapper `exec`s logcli, so no
parent process outlives it holding the token.

The wrapper resolves them in its own process through the vault crate's
`grafana` profile, which caches the address and the token sealed to the
Android hardware keystore, as it does for Home Assistant (see
[the sealed cache](home-assistant.md#the-sealed-cache)). A query costs a
fingerprint only on a cold cache. The idle window is a week and slides, so a
session of queries pays once. The promtool wrapper reads the same cache. A bare
`logcli`, `help`, `--help` and `--version` never reach Loki, so they skip the
cache and the vault entirely.

## Token Cache Commands

| Command                 | Does                                                                |
| ----------------------- | ------------------------------------------------------------------- |
| `vault grafana check`   | Resolves, from the cache or the vault, and reports the token length |
| `vault grafana status`  | Shows the time left on the cache, touching neither key nor vault    |
| `vault grafana refresh` | Discards the cache and resolves again: the answer to a rotation     |
| `vault grafana reset`   | Drops the cache and its hardware key                                |

No command prints the token: the wrappers resolve it in their own process.

## Android TLS and DNS

The pin installs the stock linux-arm64 Go build, which looks for CA roots
under `/etc`, where Android keeps none, and fails every request with an `x509`
error. The wrapper sets `SSL_CERT_FILE` to Termux's bundle unless the caller
already chose one.

DNS is the other half. Finding no `/etc/resolv.conf`, the Go resolver queries
`localhost:53`, which answers only while the Android Terminal app's VM runs its
dnsmasq there. So a query resolves Grafana's host the way native tools do,
through Android's resolver and the DNS the network hands out, and runs logcli
under proot with a hosts file mapping it, which Go reads before DNS. A host that
doesn't resolve falls back to running logcli plainly, where the VM's dnsmasq
still answers if it's up. The `chezmoi` entry in
[`disable-tools.toml.tmpl`](../home/dot_config/mise/conf.d/disable-tools.toml.tmpl) still hits the
`localhost:53` limit.
