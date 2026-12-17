# deny-unsafe-commands

A `PreToolUse` hook that refuses an agent's shell command before it runs when the command would print a vault secret or end PowerShell processes by name. A printed secret persists in the transcript, and deleting the message does not unwrite it. `install:binaries` builds the crate and installs it as `~/.local/bin/deny-unsafe-commands`. See [`docs/claude-code.md`](https://github.com/gtbuchanan/dotfiles/blob/main/docs/claude-code.md) for the hook wiring and [`docs/bitwarden.md`](https://github.com/gtbuchanan/dotfiles/blob/main/docs/bitwarden.md) for the secrets it protects.

## Hook contract

```text
deny-unsafe-commands claude
```

The binary reads the tool-call payload on stdin and takes every `command` string at any depth, so a second field carrying the same key cannot walk the guard off the real command. A refusal is a `PreToolUse` JSON `deny` on stdout whose reason names what to run instead, since a refusal without an alternative invites a workaround. Silence and exit 0 let the call through to the agent's own permission handling.

Failures close rather than open:

- An unknown or missing agent argument exits 2, which blocks the call under Claude Code, so a misconfigured hook refuses everything instead of allowing it.
- A payload that is not JSON is denied.
- A denial that cannot be written to stdout exits 2, which blocks without a reason.

## What the guard refuses

Vault commands are refused when they print a credential.

- **Allowlists.** For `hass-vault`, `bw-session-windows`, `sops-age-key` and `grafana-vault`, only the subcommands that report shape pass (`check`, `status` and the like). An empty subcommand is on no list, because these helpers default to the one that prints. A subcommand added upstream stays refused until someone has reviewed it.
- **`bw session`.** Only `check`, `lock`, `reset` and `status` pass, so `key` and a bare `bw session` are refused.
- **`bw` itself** is a denylist: `create`, `edit`, `export`, `get`, `list`, `login`, `receive`, `serve` and `unlock`. An allowlist would also refuse `bw sync` and `bw generate` for no secrecy gain, and friction with no payoff teaches an agent to route around a guard.
- **`bwbio`** and the `ssh-askpass`, `ssh-askpass-bw` and `ssh-askpass-termux` helpers are refused outright, since each writes a secret to stdout for another program to read.

Termination commands (`kill`, `killall`, `pkill`, `Stop-Process`, `taskkill`, `spps`, a `.Kill()` call, a CIM or WMI `Terminate`) are refused when they name a PowerShell process anywhere in the command, or any glob or regex pattern. A name or pattern kill reaches every pwsh on the machine: other agent sessions, the user's terminals and the harness's own shell host. Killing by exact pid stays allowed.

## Parsing limits of the string matcher

The guard sees the command the agent asked to run, never what that command spawns, and it is no sandbox: a determined caller can obfuscate past any string matcher. It guards against the accident.

The command is lowercased once, since PowerShell resolves names case-insensitively. It is then cut at every character that can end a command, quotes included, so each fragment starts where a command name would. That reaches `foo && sops-age-key`, `pwsh -c "sops-age-key identity"` and a command behind an environment assignment, `sudo`, `env` or a nested shell (to three levels). It also leaves `cat .../sops-age-key.ps1` and `grep identity ...` alone, because the tool name is not in command position. The binary name is the last path component without `.bat`, `.cmd`, `.exe`, `.ps1` or `.sh`.

Cutting on quotes means prose inside a quoted argument reads as a command, so `echo "sops-age-key identity"` is refused. A refused echo is recoverable and a leaked token is not.

## Adding a guarded command

A new vault helper goes in `src/vault.rs` as an allowlist of its non-emitting subcommands, with a matching reason in `src/denial.rs`. Tests live in `tests/command_guard` and next to each module.
