# Loki Log Queries

[`logcli`](https://grafana.com/docs/loki/latest/query/logcli/) queries the
homelab's Loki from the terminal, so an agent session can read container logs
without SSH. Wired up on **Termux, personal hosts**.

## File Map

| File                                                                                                | Role                                                              |
| --------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------- |
| [`home/dot_config/mise/conf.d/loki.toml`](../home/dot_config/mise/conf.d/loki.toml)                 | The `loki-logcli` pin                                             |
| [`home/dot_local/bin/wrappers/executable_logcli`](../home/dot_local/bin/wrappers/executable_logcli) | Supplies the address, the CA bundle and the token to logcli alone |
| [`home/dot_local/lib/bw-vault-termux.sh`](../home/dot_local/lib/bw-vault-termux.sh)                 | Vault session and sync-then-search, shared on Termux              |
| [`test/logcli_wrapper_test.sh`](../test/logcli_wrapper_test.sh)                                     | shUnit2 suite, every CI leg (`mise run test:shunit2`)             |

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
custom field named `Loki Token` and Grafana's base URL as its first URI. The
wrapper appends the proxy path to that URL. The address lives in the vault
because this repository is public and the homelab's hostname is not. The
wrapper refuses a URI that is not `https://`. `LOGCLI_VAULT_ITEM` searches
another name.

The search is loose, so the wrapper narrows its hits to items with a non-empty
`Loki Token` and refuses to guess between two. The wrapper takes the session
once per run and syncs before searching, following the
[rules for vault readers](bitwarden.md#rules-for-vault-readers), so a rotated
token is picked up on the next query.

## Token Scope and Prompts

The token reaches logcli as `LOKI_BEARER_TOKEN` in its environment, never in
argv, where any process listing shows it. The wrapper `exec`s logcli, so no
parent process outlives it holding the token.

Nothing is cached, so every query costs a fingerprint. That keeps an agent's
Loki queries visible, as [sops](sops.md#sops-session-scope) does for
decryption. A bare `logcli`, `help`, `--help` and `--version` never reach Loki,
so they skip the vault.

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
