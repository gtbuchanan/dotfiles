# promtool

Termux wrapper that runs [promtool](https://prometheus.io/docs/prometheus/latest/command-line/promtool/) queries against the homelab's Prometheus through Grafana's data source proxy (the provisioned `prometheus` uid). It uses the same Viewer token and `grafana` vault profile as the logcli wrapper, so a warm cache serves both. On non-Unix targets it exits 1.

## Command-line rewrite

promtool reads neither the server nor credentials from the environment, so the wrapper rewrites a query's arguments:

- `promtool query instant|range|series|labels ...` takes the proxy as the positional server after the subcommand.
- `promtool query analyze ...` takes it as `--server`.

The subcommand must come immediately after the program name; `promtool --verbose query instant` passes through unrewritten. Everything else works on local files and passes through untouched, without asking the vault. Help and version flags also pass through.

A caller's `--server` or `--http.config.file`, in `--flag x` or `--flag=x` form, is refused before the vault is asked: either would send the token elsewhere or replace the config that carries it. The check compares bytes, so a non-UTF-8 argument cannot hide one.

## Token handoff on a file descriptor

promtool accepts credentials only through `--http.config.file`. The wrapper writes an HTTP client config with the token as a bearer credential into an anonymous pipe, clears close-on-exec on the read end, and passes `/dev/fd/<n>` as the file. The token touches no disk and no argv, and the descriptor survives the `exec` into promtool. The write happens before the exec, so the config must fit the pipe buffer.

## Android TLS and DNS

Same limits and handling as logcli: a query runs promtool through `~/.local/lib/termux-proxy-exec`, which supplies the proxy and the CA bundle. See the `logcli` crate. promtool's client ignores `HTTPS_PROXY` by default, so the config also sets `proxy_from_environment: true`. The token's descriptor survives the script's `exec` too.

## Exit status

A missing mise shim exits 127 with a `mise install` hint; otherwise promtool's own status passes through.
