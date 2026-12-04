# Prometheus Queries

[`promtool`](https://prometheus.io/docs/prometheus/latest/command-line/promtool/)
queries the homelab's Prometheus from the terminal, so an agent session can
read metrics without SSH. Wired up on **Termux, personal hosts**.

## File Map

| File                                                                                                    | Role                                                                 |
| ------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------- |
| [`home/dot_config/mise/conf.d/prometheus.toml`](../home/dot_config/mise/conf.d/prometheus.toml)         | The `promtool` pin                                                   |
| [`home/dot_local/bin/wrappers/executable_promtool`](../home/dot_local/bin/wrappers/executable_promtool) | Inserts the server and hands promtool the token on a file descriptor |
| [`test/promtool_wrapper_test.sh`](../test/promtool_wrapper_test.sh)                                     | shUnit2 suite, every CI leg (`mise run test:shunit2`)                |

## Grafana Proxy Server

Prometheus is read through Grafana's data source proxy for the provisioned
`prometheus` uid, with the same Viewer token and vault item the logcli wrapper
uses. `grafana-vault` resolves and caches both, so a warm cache serves either
CLI; [`loki.md`](loki.md#token-vault-item) covers the item and
[the cache commands](loki.md#token-cache-commands).

promtool reads neither the server nor credentials from the environment, so the
wrapper rewrites the command line. `query instant`, `range`, `series` and
`labels` get the proxy as their positional server, and `query analyze` gets it
as `--server`. The subcommand has to come first: `promtool query instant up`.
A caller-supplied `--server` or `--http.config.file` is refused, since either
would send the token elsewhere or replace the config carrying it.

Everything else promtool does works on local files and passes through
untouched, without asking `grafana-vault`, so it never raises a prompt.

## Token Handoff

promtool takes credentials only from `--http.config.file`. The wrapper writes
that config, with the token as a bearer credential, into a pipe on file
descriptor 3 and passes `/dev/fd/3`. The YAML is built by bash's builtin
`printf`, so no process's argv holds the token, and nothing reaches disk.

The TLS and DNS limits of a stock Go build on Android apply here as they do to
logcli; see [`loki.md`](loki.md#android-tls-and-dns).
