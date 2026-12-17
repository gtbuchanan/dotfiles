# gh-stack

Termux launcher for the `gh stack` extension. The extension publishes only a static linux-arm64 release, which the Termux DSC document installs as `release/gh-stack-linux-arm64` beside this launcher in gh's extension directory. The launcher finds it from its own executable path and exits 127 when it cannot determine that path. On non-Unix targets it exits 1.

## Name resolution and CA bundle

The release cannot resolve names through Android, so the launcher resolves the hosts of the servers gh is logged in to and hands the release a hosts file under proot. When that cannot be had, it runs under proot with Termux's `resolv.conf` bound. It also sets `SSL_CERT_FILE` to Termux's CA bundle, since the release looks for roots at the standard paths.

## Hosts taken from gh's config

The top-level keys of gh's `hosts.yml` are the servers. The launcher looks where gh does: `GH_CONFIG_DIR`, else `gh` under `XDG_CONFIG_HOME` or the home default. For `github.com` it adds `api.github.com`, which GitHub serves from a separate host; Enterprise servers serve the API under their own host. A missing or unparsable file yields no hosts.
