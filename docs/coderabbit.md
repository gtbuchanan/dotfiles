# CodeRabbit

CodeRabbit ships in two pieces in this repo: the **CLI** (`coderabbit`,
a native Linux/macOS binary) and the **Claude Code plugin**
(`coderabbit@claude-plugins-official`, which provides the
`coderabbit:coderabbit-review` and `coderabbit:autofix` skills). The
CLI has no native Windows build, so on Windows a forwarder runs the
copy installed inside WSL.

## File Map

| File                                                                                                                                                        | Role                                                                               |
| ----------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------- |
| [`crates/coderabbit`](../crates/coderabbit)                                                                                                                 | Windows forwarder: runs the CLI in WSL with the caller's repository handed over    |
| [`.config/mise/tasks/install/binaries`](../.config/mise/tasks/install/binaries)                                                                             | Installs the forwarder into `~/.local/bin` on Windows                              |
| [`home/.chezmoiscripts/linux/run_onchange_after_coderabbit-install.sh`](../home/.chezmoiscripts/linux/run_onchange_after_coderabbit-install.sh)             | Native CLI install via `cli.coderabbit.ai/install.sh` (runs inside WSL on Windows) |
| [`home/.chezmoiscripts/windows/run_onchange_after_claude-configure.ps1.tmpl`](../home/.chezmoiscripts/windows/run_onchange_after_claude-configure.ps1.tmpl) | `claude plugin install coderabbit` (Windows-only, alongside the LSP plugins)       |
| [`home/dot_claude/settings.json.tmpl`](../home/dot_claude/settings.json.tmpl)                                                                               | Enables `coderabbit@claude-plugins-official`                                       |

## CLI Install

On Linux and macOS the install script runs upstream's installer, which
drops a native binary into `~/.local/bin/`. On Windows the same script
runs **inside WSL**: it lives under [`.chezmoiscripts/linux/`](../home/.chezmoiscripts/linux/), which
only fires on Linux hosts, and the WSL distro counts. The Windows side
never gets a native binary; the forwarder below reaches into WSL
instead.

## Windows WSL Forwarder

On Windows, `coderabbit` is `coderabbit.exe`, built from
[`crates/coderabbit`](../crates/coderabbit) by `install:binaries`. Being
an executable, it receives its arguments already split, whichever shell
calls it, and hands them to WSL unparsed. Three problems sit between the
caller and the CLI:

- **Argument re-parsing.** `wsl <command> <args>` joins the arguments
  into a line for the Linux shell, which splits them again, and a `.bat`
  wrapper adds cmd's own re-parse of `%*`, where `|`, `&`, `<` and `>`
  become operators. The forwarder calls `wsl --exec`, which passes each
  argument to the process as it is, running a fixed `sh -c` script that
  finds the CLI under the WSL user's home and execs it with `"$@"`.
- **Worktree detection.** A linked worktree has a `.git` _file_ in
  place of a `.git` _directory_, and Git for Windows writes the gitdir
  it names in Windows form (`gitdir: C:/...`). Git inside WSL can't
  resolve that path, so no Linux tool, the CLI included, finds the
  repository from a worktree created on Windows. The forwarder
  resolves the work tree and gitdir on the Windows side with
  `git rev-parse` and passes them in as `GIT_WORK_TREE` and `GIT_DIR`,
  which the CLI uses verbatim. Outside a repository it passes neither.
- **Path translation across the WSL boundary.** WSL's `WSLENV`
  mechanism rewrites the exported paths from Windows form to Linux
  form when the child process starts inside WSL. The forwarder appends
  its two variables to any `WSLENV` the caller already set.

## Claude Code Plugin

Separate from the CLI, the `coderabbit` plugin from the official Claude
Code marketplace exposes two skills:

- `coderabbit:coderabbit-review` — runs a review pass on pending
  changes.
- `coderabbit:autofix` — surfaces existing review-thread feedback from
  GitHub and applies fixes with per-change approval.

The plugin is enabled in [`home/dot_claude/settings.json.tmpl`](../home/dot_claude/settings.json.tmpl). On
Windows it's installed by the `claude-configure` script, which calls
`claude plugin install coderabbit` alongside the LSP plugins (the
`claude plugin` CLI can't be driven from `settings.json`, so it has to
live in a `run_onchange` script — see [`claude-code.md`](claude-code.md)
for the wider picture).
