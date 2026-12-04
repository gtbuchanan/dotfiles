# Coding Agent Sandbox (agentbox)

[agent-sandbox](https://github.com/mattolson/agent-sandbox) runs a coding agent
(Claude Code, Codex, Gemini and others) in a container that reaches the network
only through an allowlisting proxy. Its `agentbox` CLI generates a Compose stack
per project and drives it with the docker CLI. Installed through mise on every
platform, from a fork on Windows.

## agentbox File Map

| File                                                                                                                                                                                    | Role                                                                                                                |
| --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------- |
| [`home/.chezmoidata/agentbox.yaml`](../home/.chezmoidata/agentbox.yaml)                                                                                                                 | The upstream version, tracked by Renovate, and the Windows fork's version                                           |
| [`home/dot_config/mise/conf.d/agentbox.toml.tmpl`](../home/dot_config/mise/conf.d/agentbox.toml.tmpl)                                                                                   | Installs it through mise's `github:` backend, from the fork on Windows                                              |
| [`home/dot_config/agent-sandbox/private_secrets/create_private_anthropic.oauth-token.tmpl`](../home/dot_config/agent-sandbox/private_secrets/create_private_anthropic.oauth-token.tmpl) | The Claude Code token the proxy injects, from Dashlane on work Windows hosts and Bitwarden on personal Termux hosts |

## Why agent-sandbox Over a Hand-Rolled Firewall

A proxy that filters by hostname checks every connection against the policy, so
a host that moves to a new address or answers from a different CDN edge stays
reachable. A firewall that resolves an allowlist into addresses at startup loses
both. The agent container's own iptables rules admit nothing but the proxy,
which runs in a separate container the agent cannot reach into.

The design needs no ipset, which the kernel behind Android's Terminal VM lacks
(see [`avf.md`](avf.md)). Anthropic's reference devcontainer depends on ipset and
fails there at its first rule; agent-sandbox ran on that VM with its egress
checks passing.

## Using agentbox on Termux

Termux's mise installs the `linux_arm64` release, which runs on bionic as it
is. agentbox makes no network calls of its own, since every pull and digest
lookup goes through the docker CLI, so it needs neither the proot resolver nor
the CA bundle that other Go binaries here do.

Its Compose stack bind-mounts the project and `~/.config/agent-sandbox/secrets`,
both resolved in the VM. `avf mount` shares the secrets directory at its own
path, but projects only under `~/code`, so run agentbox from a repository there
(see [`avf.md`](avf.md#bind-mounts-outside-code)).

`agentbox up` runs Compose in the foreground and stops the stack on Ctrl+C. Give
it a pane of its own, or start the stack detached with `agentbox compose up -d`.

## Authenticating Claude Code Through the Proxy

Rather than logging in inside each sandbox, the proxy can put a
`claude setup-token` token on every request to `api.anthropic.com`, so Claude
Code in the container holds only a placeholder. chezmoi writes the token to
`~/.config/agent-sandbox/secrets/anthropic.oauth-token` from the password of an
entry named "Claude Code Token - Agent Sandbox": in Dashlane on work Windows
hosts, and in Bitwarden on personal Termux hosts, where chezmoi's `bw` reaches
the [`bw` wrapper](bitwarden.md#cli-wrapper-on-termux) and its cached session,
so the read costs a fingerprint. Personal Windows hosts follow once they have
the same wrapper. The proxy reads the file on every request.

chezmoi writes the file only while it is missing, so the vault is read once
rather than on every apply. Renewing the token, about once a year, takes a new
`claude setup-token`, the vault entry updated, the file deleted, and
`chezmoi apply --force ~/.config/agent-sandbox/secrets/anthropic.oauth-token`.
The `--force` answers chezmoi's question about a file it wrote that has since
gone.

agentbox has no host-wide policy layer, so each project needs two edits. In
`.agent-sandbox/policy/user.agent.claude.policy.yaml`:

```yaml
domains:
  - host: api.anthropic.com
    transform:
      request:
        headers:
          Authorization:
            secret: anthropic.oauth-token
            transform:
              type: bearer
        on_existing_header: replace
    rules:
      - schemes: [https]
```

And in `.agent-sandbox/compose/user.agent.claude.override.yml`, a placeholder
that makes Claude Code send the header the proxy replaces:

```yaml
services:
  agent:
    environment:
      CLAUDE_CODE_OAUTH_TOKEN: placeholder-replaced-by-proxy
```

`agentbox proxy reload` applies the policy, and recreating the agent container
applies the variable. On Windows every injection logs an `unsafe_permissions`
warning: the NTFS bind mount reports mode 0777 to the proxy.

## Using agentbox on Windows

Upstream publishes no Windows build, so Windows installs a prerelease of
[gtbuchanan/agent-sandbox](https://github.com/gtbuchanan/agent-sandbox) until
[mattolson/agent-sandbox#214](https://github.com/mattolson/agent-sandbox/issues/214)
lands. Each release is an upstream tag plus two commits: one falls back to the
user profile when `HOME` is unset, as it is in PowerShell and cmd, and one adds
the Windows zip archives. It runs against Docker Desktop's Linux engine.

To follow a new upstream release, cherry-pick both commits onto its tag, push a
`v<version>-windows.<n>` tag to the fork, publish the draft its release workflow
creates as a prerelease, and bump `agentbox_windows_version` by hand. Renovate
offers a prerelease only for the same major.minor.patch, so it would never
carry this pin to the next upstream version. Once upstream ships Windows
builds, drop the fork from the template and the data file.
