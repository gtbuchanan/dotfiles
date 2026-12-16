# logcli

Termux wrapper that runs [logcli](https://grafana.com/docs/loki/latest/query/logcli/) against the homelab's Loki. Loki has no route of its own, so the wrapper points logcli at Grafana's data source proxy (the provisioned `loki` uid) and authenticates with a Viewer service-account token sent as a bearer credential. On non-Unix targets it exits 1.

## Credentials and environment

The vault's `grafana` profile supplies Grafana's address and the token. The wrapper sets `LOKI_ADDR` (address plus the proxy path) and `LOKI_BEARER_TOKEN` on the child and `exec`s it, so the token stays out of argv and no parent holds it. The promtool wrapper reads the same cache. `GRAFANA_VAULT_ITEM` selects a different vault item name. The item layout and the cache commands (`vault grafana check|status|refresh|reset`) are in the vault README; the homelab side is in [`docs/loki.md`](https://github.com/gtbuchanan/dotfiles/blob/main/docs/loki.md).

## Arguments the wrapper refuses or skips

The token is good for one Grafana, so any `--addr`, in `--addr x` or `--addr=x` form and even beside `--help`, is refused before the vault is asked. The check compares bytes, so a non-UTF-8 argument cannot slip through. The wrapper also overwrites a caller's `LOKI_ADDR`, which `--addr` would otherwise outrank.

A bare `logcli`, `help`, `-h`, `--help`, `--help-long`, `--help-man` and `--version` never reach Loki. They run without touching the vault, so a cold cache raises no prompt.

## Android TLS and DNS

The pin installs the stock linux-arm64 Go build, which looks for CA roots under `/etc`, where Android keeps none, and fails every request with an `x509` error. The wrapper sets `SSL_CERT_FILE` to Termux's bundle unless the caller already set one.

DNS is the other half. Finding no `/etc/resolv.conf`, the Go resolver queries `localhost:53`, which answers only while the Android Terminal app's VM runs its dnsmasq there. So for a query the wrapper resolves Grafana's host the way native tools do, through Android's resolver and the DNS the network hands out, and runs logcli under proot with a hosts file mapping it, which Go reads before DNS. A host that does not resolve falls back to running logcli plainly, where the VM's dnsmasq still answers if it is up. The `chezmoi` entry in the repo's mise `disable-tools` config still hits the `localhost:53` limit.

## Exit status

A missing mise shim exits 127 with a `mise install` hint; otherwise logcli's own status passes through.
