# CodeRabbit

CodeRabbit ships in two pieces in this repo: the **CLI** (`coderabbit`,
a native Linux/macOS binary) and the **Claude Code plugin**
(`coderabbit@claude-plugins-official`, which provides the
`coderabbit:coderabbit-review` and `coderabbit:autofix` skills). The
CLI has no native Windows build, so on Windows a forwarder runs the
copy installed inside WSL.

## File Map

| File                                                                                                                                            | Role                                                                               |
| ----------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------- |
| [`crates/coderabbit`](../crates/coderabbit/README.md)                                                                                           | Windows forwarder: runs the CLI in WSL with the caller's repository handed over    |
| [`.config/mise/tasks/install/binaries`](../.config/mise/tasks/install/binaries)                                                                 | Installs the forwarder into `~/.local/bin` on Windows                              |
| [`home/.chezmoiscripts/linux/run_onchange_after_coderabbit-install.sh`](../home/.chezmoiscripts/linux/run_onchange_after_coderabbit-install.sh) | Native CLI install via `cli.coderabbit.ai/install.sh` (runs inside WSL on Windows) |
| [`home/.chezmoitemplates/dsc/user/claude-plugins.yaml`](../home/.chezmoitemplates/dsc/user/claude-plugins.yaml)                                 | Installs the plugin on every OS with `claude`                                      |
| [`home/dot_claude/settings.json.tmpl`](../home/dot_claude/settings.json.tmpl)                                                                   | Enables `coderabbit@claude-plugins-official`                                       |

## CLI Install

On Linux and macOS the install script runs upstream's installer, which
drops a native binary into `~/.local/bin/`. On Windows the same script
runs **inside WSL**: it lives under [`.chezmoiscripts/linux/`](../home/.chezmoiscripts/linux/), which
only fires on Linux hosts, and the WSL distro counts. The Windows side
never gets a native binary; `coderabbit.exe`, built from
[`crates/coderabbit`](../crates/coderabbit/README.md) by `install:binaries`,
reaches into WSL instead.

## Claude Code Plugin

Separate from the CLI, the `coderabbit` plugin from the official Claude
Code marketplace exposes two skills:

- `coderabbit:coderabbit-review` — runs a review pass on pending
  changes.
- `coderabbit:autofix` — surfaces existing review-thread feedback from
  GitHub and applies fixes with per-change approval.

The plugin is enabled in [`home/dot_claude/settings.json.tmpl`](../home/dot_claude/settings.json.tmpl) and
installed by the user DSC document's `claude-plugins` shard, on every OS
with `claude`. See [`claude-code.md`](claude-code.md) for the wider
picture.
