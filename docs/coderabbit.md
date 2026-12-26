# CodeRabbit

CodeRabbit ships in two pieces in this repo: the **CLI** (`coderabbit`,
a native Linux/macOS binary) and the **Claude Code plugin**
(`coderabbit@claude-plugins-official`, which provides the
`coderabbit:coderabbit-review` and `coderabbit:autofix` skills). The
CLI has no native Windows build, so on Windows a forwarder runs the
copy installed inside WSL.

## File Map

| File                                                                                                                                                                                                                                                           | Role                                                                            |
| -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------- |
| [`crates/coderabbit`](../crates/coderabbit/README.md)                                                                                                                                                                                                          | Windows forwarder: runs the CLI in WSL with the caller's repository handed over |
| [`.config/mise/tasks/install/binaries`](../.config/mise/tasks/install/binaries)                                                                                                                                                                                | Installs the forwarder into `~/.local/bin` on Windows                           |
| [`home/.chezmoidata/coderabbit.yaml`](../home/.chezmoidata/coderabbit.yaml)                                                                                                                                                                                    | The pinned CLI release, which Renovate tracks                                   |
| [`home/.chezmoitemplates/install-coderabbit.sh`](../home/.chezmoitemplates/install-coderabbit.sh)                                                                                                                                                              | Runs the pinned release's installer                                             |
| [`home/.chezmoiscripts/linux/run_onchange_after_10-coderabbit-install.sh.tmpl`](../home/.chezmoiscripts/linux/run_onchange_after_10-coderabbit-install.sh.tmpl), [`darwin/…`](../home/.chezmoiscripts/darwin/run_onchange_after_10-coderabbit-install.sh.tmpl) | Include the partial on Linux (inside WSL on Windows) and macOS                  |
| [`test/install_coderabbit.bats`](../test/install_coderabbit.bats)                                                                                                                                                                                              | bats suite for the partial                                                      |
| [`home/.chezmoitemplates/dsc/user/claude-code.yaml`](../home/.chezmoitemplates/dsc/user/claude-code.yaml)                                                                                                                                                      | Installs Claude and the plugin on every OS                                      |
| [`home/dot_claude/settings.json.tmpl`](../home/dot_claude/settings.json.tmpl)                                                                                                                                                                                  | Enables `coderabbit@claude-plugins-official`                                    |

## CLI Install

On Linux and macOS the install script runs the installer that the pinned
release publishes at `cli.coderabbit.ai/releases/<version>/install.sh`,
which verifies a signature over the release's `SHA256SUMS` and drops a
native binary into `~/.local/bin/`. A version bump changes the rendered
script, so it runs again then. The script keeps the installer from
editing a shell profile and from prompting for a login or skills. On Windows the same script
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
installed by the user DSC document's `claude-code` shard, on every OS.
See [`claude-code.md`](claude-code.md) for the wider
picture.
