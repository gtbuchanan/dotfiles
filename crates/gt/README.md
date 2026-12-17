# gt

Termux launcher for the Gitea CLI. Termux packages no `gt`, so the launcher runs the static linux-arm64 release that the DSC user document installs as `~/.local/share/gitea-cli/release/gt`. On non-Unix targets it exits 1.

## Name resolution and CA bundle

That build cannot resolve names through Android, so the launcher reads the servers gt is logged in to, resolves their hosts, and hands gt a hosts file under proot. If that cannot be had, it runs under proot with Termux's `resolv.conf` bound. It also sets `SSL_CERT_FILE` to Termux's CA bundle unless the caller set one.

The servers are the keys of the top-level `hosts` map in `gitea-cli/hosts.yml`, under `XDG_CONFIG_HOME` or the installed home's default config directory. A missing or unparsable file yields no hosts rather than an error.

## SSH-signed logins

`gt auth login --ssh-agent-key` stores no token. It signs each request with the agent-held key, which gt finds only through `SSH_AUTH_SOCK`. The launcher sources Termux's agent script, so the agent starts and is seeded on demand, and exports the socket to gt. Agent seeding is described in [`docs/ssh.md`](https://github.com/gtbuchanan/dotfiles/blob/main/docs/ssh.md).
