# Worktrunk

[Worktrunk](https://worktrunk.dev)'s `wt` CLI replaces raw `git worktree`
across every platform this repo supports. This doc covers how the pieces
fit together; individual files document themselves. Agent-facing usage
rules live in [`home/dot_config/AGENTS.md.tmpl`](../home/dot_config/AGENTS.md.tmpl)
(`## Worktrees`) and [`home/dot_claude/CLAUDE.md.tmpl`](../home/dot_claude/CLAUDE.md.tmpl)
(`## Worktree Sessions`).

## File Map

| File                                                                                                                                | Role                                                                |
| ----------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------- |
| [`crates/wt-hooks/`](../crates/wt-hooks/)                                                                                           | `pre-start` and `post-start` hooks, installed by `install:binaries` |
| [`home/.chezmoiexternal.yaml.tmpl`](../home/.chezmoiexternal.yaml.tmpl)                                                             | Skill archive → `~/.agents/skills/worktrunk/`                       |
| [`home/.chezmoitemplates/worktrunk-config.toml`](../home/.chezmoitemplates/worktrunk-config.toml)                                   | Shared user-config template                                         |
| [`home/AppData/Roaming/worktrunk/config.toml.tmpl`](../home/AppData/Roaming/worktrunk/config.toml.tmpl)                             | Renders shared config on Windows (`%APPDATA%`)                      |
| [`home/dot_bashrc.tmpl`](../home/dot_bashrc.tmpl)                                                                                   | Bash shell integration                                              |
| [`home/dot_config/mise/conf.d/worktrunk.toml`](../home/dot_config/mise/conf.d/worktrunk.toml)                                       | Pinned version, binary and skill (Renovate-tracked)                 |
| [`home/dot_config/powershell/profile.d/40-integrations.ps1.tmpl`](../home/dot_config/powershell/profile.d/40-integrations.ps1.tmpl) | PowerShell shell integration                                        |
| [`home/dot_config/worktrunk/config.toml.tmpl`](../home/dot_config/worktrunk/config.toml.tmpl)                                       | Renders shared config on Linux/macOS/Android (XDG)                  |
| [`home/winget.yaml.tmpl`](../home/winget.yaml.tmpl)                                                                                 | App Execution Alias removal                                         |

## `wt` Resolution Per Platform

On every platform, worktrunk is a pin in the
[global mise config](mise.md#global-mise-config-fragments); the release
declares both `wt` and `git-wt`, so mise shims each of them.

### Windows

Windows Terminal registers its own `wt.exe` as an App Execution Alias in
`%LOCALAPPDATA%\Microsoft\WindowsApps\`, and an alias shadows PATH no matter
where the shims sit, so [`home/winget.yaml.tmpl`](../home/winget.yaml.tmpl)
deletes the alias file (the `wtAppAlias` xScript resource — there is no Windows
API for managing aliases, so the shim is deleted directly). With it gone, `wt`
resolves to mise's shim.

**Why the name has to be `wt`, rather than driving `git-wt`:**
`wt config shell init <shell>` emits both a wrapper function and a clap tab
completer. The completer's `-CommandName` is hardcoded to the binary's clap
name (`wt`) — passing `--cmd=git-wt` retargets the wrapper function but not the
completer. The shim being `wt.exe` lets the default init output drive both.

### Linux / macOS

The mise pin puts `wt` on PATH directly; there is no `wt.exe` collision to work
around.

### Android (Termux)

The same as Linux and macOS. Termux packages no worktrunk, and mise there
resolves linux-arm64 assets (see
[the Termux fragment](mise.md#global-mise-config-termux-fragment)), for which
worktrunk publishes an `aarch64-unknown-linux-musl` static binary that runs
unmodified on bionic.

## User Config

One shared template, two thin wrappers:

- [`home/.chezmoitemplates/worktrunk-config.toml`](../home/.chezmoitemplates/worktrunk-config.toml) — shared template
- [`home/dot_config/worktrunk/config.toml.tmpl`](../home/dot_config/worktrunk/config.toml.tmpl) → `~/.config/worktrunk/config.toml` (Linux/macOS/Android)
- [`home/AppData/Roaming/worktrunk/config.toml.tmpl`](../home/AppData/Roaming/worktrunk/config.toml.tmpl) → `%APPDATA%\worktrunk\config.toml` (Windows)

[`.chezmoiignore`](../home/.chezmoiignore) excludes `.config/worktrunk` on Windows (the binary
reads `%APPDATA%` there). Edit the shared template to change config on
every platform.

### Pre-Start

The config wires worktrunk `pre-start` to `wt-hooks pre-start`, a subcommand of the binary
built from [`crates/wt-hooks`](../crates/wt-hooks/). It mirrors the primary worktree's untracked
per-checkout files. Add new blocking steps there.

It leaves trust in the worktree's mise config to mise, which extends the main checkout's trust to
its worktrees and trusts a project's config on any mise command typed in its terminal.

### Post-Start

The config wires worktrunk `post-start` to `wt-hooks post-start`, a subcommand of the same
binary. Add new slow, non-blocking steps there (e.g., dependency installation).

When the worktree's mise config is untrusted, `wt-hooks post-start` runs no project setup — not
the `prepare` task and not the package-manager fallback, whose install lifecycle scripts come
from the same checkout — and reports the skip on stderr. A worktree lands there when its config
needs trust and nothing has trusted the repository's main checkout, as in a fresh clone whose
first act is `wt switch --create`. Read the config, then `mise trust` in the main checkout and
run the setup by hand.

It also skips the setup for a fork's pull request, which `wt switch pr:<n>` checks out with every
step's code coming from the fork: mise extends the main checkout's trust to the worktree by path,
and install scripts never consult trust. worktrunk passes the number as `--pr`, and the hook asks
`gh pr view` whether the request crosses repositories; a failed lookup, or a GitLab `mr:<n>`,
counts as a fork. A pull request from another branch of the same repository gets its setup, since
push access is the boundary trusted here.

## Skill

The worktrunk skill ships as a chezmoi external archive whose version the
template reads from the binary's mise pin in `worktrunk.toml`, so a Renovate
bump of that pin updates both together. Deployed to
`~/.agents/skills/worktrunk/`.
