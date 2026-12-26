# Worktrunk

[Worktrunk](https://worktrunk.dev)'s `wt` CLI replaces raw `git worktree`
across every platform this repo supports. This doc covers how the pieces
fit together; individual files document themselves. Agent-facing usage
rules live in [`home/dot_config/AGENTS.md.tmpl`](../home/dot_config/AGENTS.md.tmpl)
(`## Worktrees`) and [`home/dot_claude/CLAUDE.md.tmpl`](../home/dot_claude/CLAUDE.md.tmpl)
(`## Worktree Sessions`).

## File Map

| File                                                                                                                                | Role                                                                                                               |
| ----------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------ |
| [`crates/wt-hooks/`](../crates/wt-hooks/)                                                                                           | The [`wt-hooks`](../crates/wt-hooks/README.md) `pre-start` and `post-start` hooks, installed by `install:binaries` |
| [`home/.chezmoitemplates/dsc/user/app-aliases.yaml`](../home/.chezmoitemplates/dsc/user/app-aliases.yaml)                           | App Execution Alias removal, in the DSC user document                                                              |
| [`home/.chezmoitemplates/worktrunk-config.toml`](../home/.chezmoitemplates/worktrunk-config.toml)                                   | Shared user-config template                                                                                        |
| [`home/AppData/Roaming/worktrunk/config.toml.tmpl`](../home/AppData/Roaming/worktrunk/config.toml.tmpl)                             | Renders shared config on Windows (`%APPDATA%`)                                                                     |
| [`home/dot_bashrc.tmpl`](../home/dot_bashrc.tmpl)                                                                                   | Bash shell integration                                                                                             |
| [`home/dot_config/mise/conf.d/skills.toml`](../home/dot_config/mise/conf.d/skills.toml)                                             | mise links the skills worktrunk ships → `~/.agents/skills/`                                                        |
| [`home/dot_config/mise/conf.d/worktrunk.toml`](../home/dot_config/mise/conf.d/worktrunk.toml)                                       | Pinned version, binary and skill (Renovate-tracked)                                                                |
| [`home/dot_config/powershell/profile.d/40-integrations.ps1.tmpl`](../home/dot_config/powershell/profile.d/40-integrations.ps1.tmpl) | PowerShell shell integration                                                                                       |
| [`home/dot_config/worktrunk/config.toml.tmpl`](../home/dot_config/worktrunk/config.toml.tmpl)                                       | Renders shared config on Linux/macOS/Android (XDG)                                                                 |

## `wt` Resolution Per Platform

On every platform, worktrunk is a pin in the
[global mise config](mise.md#global-mise-config-fragments); the release
declares both `wt` and `git-wt`, so mise shims each of them.

### Windows

Windows Terminal registers its own `wt.exe` as an App Execution Alias in
`%LOCALAPPDATA%\Microsoft\WindowsApps\`, and an alias shadows PATH no matter
where the shims sit, so the DSC user document's
[`app-aliases` shard](../home/.chezmoitemplates/dsc/user/app-aliases.yaml)
deletes the alias file through
[`Dotfiles.Windows/AppExecutionAlias`](../crates/dsc-app-alias/README.md).
Windows documents no API for managing aliases: Settings keeps its toggle in
the AppX state repository, which deleting the file leaves on. With the file
gone, `wt` resolves to mise's shim.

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

The [`wt-hooks` README](../crates/wt-hooks/README.md#pre-start-file-mirroring)
lists the files it mirrors and why it leaves mise trust alone.

### Post-Start

The config wires worktrunk `post-start` to `wt-hooks post-start`, a subcommand of the same
binary. Add new slow, non-blocking steps there (e.g., dependency installation).

It runs the mise task `prepare`, then `bootstrap`, and falls back to the package manager. It runs nothing in an untrusted checkout or for a fork's pull request; the [`wt-hooks` README](../crates/wt-hooks/README.md#post-start-project-setup) has the order and the skip rules.

## Skill

worktrunk ships its skills, `worktrunk` and `wt-switch-create`, with the
binary, and mise links them into `~/.agents/skills/` from the version its pin
in `worktrunk.toml` installs, so a Renovate bump of that pin moves them too.
See the [mise skill](mise.md#mise-skill) for how the links stay current.
