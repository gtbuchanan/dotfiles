# Prometheus Queries

[`promtool`](https://prometheus.io/docs/prometheus/latest/command-line/promtool/) queries the homelab's Prometheus from the terminal, so an agent session can read metrics without SSH. Wired up on **Termux, personal hosts**.

It reads Prometheus through Grafana's data source proxy for the provisioned `prometheus` uid, with the same Viewer token and vault item the logcli wrapper uses. The vault crate's `grafana` profile resolves and caches both, so a warm cache serves either CLI; [`loki.md`](loki.md#token-vault-item) covers the item and the [vault README](../crates/vault/README.md#usage) the cache commands.

## File Map

| File                                                                                            | Role                                                                                               |
| ----------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------- |
| [`crates/promtool/`](../crates/promtool/README.md)                                              | Inserts the server and hands promtool the token on a file descriptor; `install:binaries` builds it |
| [`home/dot_config/mise/conf.d/prometheus.toml`](../home/dot_config/mise/conf.d/prometheus.toml) | The `promtool` pin                                                                                 |
