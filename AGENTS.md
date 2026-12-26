# Chezmoi Dotfiles — Agent Guide

Cross-platform dotfiles managed with [chezmoi](https://www.chezmoi.io/) v2.62.2+.
The chezmoi root is `home/`; see `.chezmoiroot`. Deep-dive references for
cross-file configurations live in [`docs/`](docs/README.md).

## CRITICAL: All Changes Go Through Chezmoi

**NEVER edit deployed files directly** (e.g., `~/.gitconfig`, `~/.config/AGENTS.md`,
`~/.claude/settings.json`). Those files are managed by chezmoi and will be overwritten.
Always edit the corresponding source in **this repo** under `home/`, then run
`chezmoi apply` to deploy.

## Workflow

- Always pass `--no-tty` to `chezmoi apply` so it fails on interactive prompts
  instead of blocking. If it fails, report the error and let the user decide
  how to proceed.
- Never combine `--force` with a bare `chezmoi apply` (no targets) —
  `--force` discards any local drift across the entire tree without
  inspection. Always scope `--force` to the specific target(s) that need it:
  `chezmoi apply --no-tty --force <path>`. For everything else, fix the
  drift at the source or ask the user.
- Exception that needs `--force` on every apply: `~/.claude/settings.json`
  is rewritten by Claude Code at runtime (key reordering, blank-line
  stripping, fields it sets itself), so chezmoi sees drift on
  every run. When apply fails because of this, re-run targeted:
  `chezmoi apply --no-tty --force ~/.claude/settings.json`, then a normal
  `chezmoi apply --no-tty` for the rest. If a drifted field is actually
  wanted, add it to `home/dot_claude/settings.json.tmpl` first.
- Edit files under `home/`, then run `chezmoi apply <target>...` to deploy only the
  affected targets (e.g., `chezmoi apply ~/.config/starship.toml ~/.gitconfig`).
- Use bare `chezmoi apply` (no targets) when editing shared templates — files included
  by multiple outputs. Key examples: `dot_config/AGENTS.md.tmpl` (included by Claude,
  Codex, Copilot, and VS Code templates) and files in `.chezmoitemplates/`.
  Targeting a single output will leave the others stale.
- After modifying `home/winget.yaml.tmpl`, the compiled output is regenerated automatically
  by the before-script on the next `chezmoi apply`. The `dist/winget.yaml` file is generated
  output — do not edit it directly.
- Validate a new chezmoi config key with `chezmoi --source <dir> managed` before
  using it — chezmoi.io documents the development version, and an unknown key
  makes chezmoi reject the whole file.
- To preview changes without applying: `chezmoi diff`.

## Forcing run_onchange Scripts to Re-run

`run_onchange_*` scripts only fire when their rendered content's SHA256
changes. The hash is tracked in chezmoi's `entryState` bucket — deleting
the matching `scriptState` entry alone is NOT enough, because chezmoi
compares the new hash against `entryState` to decide whether to skip
the script.

To force a re-run, delete the script's `entryState` entry (keyed by the
destination path of the rendered script):

```sh
chezmoi state delete --bucket=entryState \
  --key=$HOME/.chezmoiscripts/<os>/<script>.sh
chezmoi apply --no-tty
```

Useful when the rendered content is unchanged but external state has
drifted (e.g., pnpm's global bin layout moved from `$PNPM_HOME` to
`$PNPM_HOME/bin` and globals need to be reinstalled even though their
pinned versions match).

## Keeping run_onchange Hashes Stable

`run_onchange_*` scripts fire on the SHA256 of their _rendered_ content, so
every value a template interpolates into one becomes part of its trigger —
including values that have nothing to do with what the script does.

Never render a path that tracks `--source` into a `run_onchange_` script.
`.chezmoi.sourceDir` and `.chezmoi.workingTree` both do. chezmoi exports each
to scripts as an environment variable, so read it at run time instead:

```powershell
# Not {{ .chezmoi.sourceDir }} — that renders the path into the hash.
$ChezmoiSourceDir = $env:CHEZMOI_SOURCE_DIR
```

Baked in, the hash follows the source directory rather than the script:
`chezmoi apply --source <worktree>` renders a different path and re-runs the
script for a change that never touched it, then queues another re-run for the
next apply from the usual source, which flips the path back. The winget script
did this with `.chezmoi.sourceDir`
(`home/.chezmoiscripts/windows/run_onchange_before_20-winget.ps1.tmpl`), and the
pnpm-globals install scripts with `.chezmoi.workingTree`; both read the
environment now, so no script under `.chezmoiscripts/` renders a
source-dependent path. The rule is what keeps that true — the pnpm-globals DSC
shard, which the user runners render in, names its pnpmfile through
`envvar('CHEZMOI_WORKING_TREE')` rather than the path itself.

`--source` is still the wrong way to try a worktree's changes, for a separate
reason: templates outside `.chezmoiscripts/` do render `.chezmoi.sourceDir`
into what they deploy — `10-functions.ps1.tmpl` puts it in `cmcd` — so an
apply from a worktree leaves deployed files pointing at a directory that
disappears with the branch. Run `chezmoi apply` from the main working tree
once the change has landed. To check that a worktree's templates render, use
`mise run test:templates:fast` (the hk `render-templates` step), which renders
without applying or running any script.

## File Naming Conventions

Chezmoi uses filename prefixes/suffixes to control deployment behavior:

| Prefix/Suffix          | Meaning                                                            |
| ---------------------- | ------------------------------------------------------------------ |
| `dot_`                 | Deployed with a leading `.` (e.g., `dot_gitconfig` → `.gitconfig`) |
| `private_`             | Excluded from world-readable permissions                           |
| `readonly_`            | Deployed read-only                                                 |
| `executable_`          | Deployed with execute bit set                                      |
| `.tmpl`                | Go text template; evaluated during `chezmoi apply`                 |
| `modify_`              | Script that modifies an existing target file                       |
| `run_onchange_before_` | Script run before apply when its content changes                   |
| `run_onchange_after_`  | Script run after apply when its content changes                    |
| `remove_`              | Ensures the target path is removed                                 |

Prefixes may be combined, e.g., `private_dot_ssh/`.

## Template Variables

Key variables available in `.tmpl` files:

| Variable      | Values                                                 | Description                                                        |
| ------------- | ------------------------------------------------------ | ------------------------------------------------------------------ |
| `.chezmoi.os` | `windows`, `linux`, `darwin`, `android`                | Host OS                                                            |
| `.codeDir`    | `Code` (Windows), `code` (other)                       | Dev-repo dir leaf under `$HOME`, cased per platform                |
| `.hosttype`   | `personal`, `ewn`                                      | Host type (personal or company)                                    |
| `.osid`       | `linux-ubuntu`, `windows`, `darwin`, etc.              | OS identifier                                                      |
| `.wsl`        | `true`/`false`                                         | Running under WSL                                                  |
| `.font`       | `CaskaydiaCove Nerd Font` (darwin), `CaskaydiaCove NF` | Nerd Font family as the OS reports it                              |
| `.fontpack`   | `CascadiaCode`                                         | Nerd Font package name                                             |
| `.email`      | string                                                 | Signing email, varies by host type                                 |
| `.signingkey` | string                                                 | SSH public key where `.sshsigning`, else GPG key ID; per host      |
| `.sshsigning` | `true`/`false`                                         | Git signs over SSH rather than GPG; read via `get` (may be absent) |

## Directory Structure

```text
package.json                       # Dev-tooling devDependencies; Renovate-managed
pnpm-workspace.yaml                # pnpm catalogs: dev toolchain + globals (pnpm add -g)
turbo.json, tsconfig.*.json        # Generated by `gtb sync`; `mise run build:ci` runs the pipeline
crates/                            # Rust crates for command wrappers, in the root Cargo workspace (not deployed)
packages/                          # pnpm workspace packages apply-time code runs from (not deployed)
scripts/                           # Repo-local dev/lint scripts wired into hk (not deployed)
test/                              # bats suites (turbo's check) and Pester suites (`mise run test:pester:fast`) (not deployed)
home/
├── .chezmoi.yaml.tmpl           # Chezmoi config; prompts for hosttype on first run
├── .chezmoiexternal.yaml.tmpl   # External resources fetched during apply (skills, vim-plug, ~/Code dev repos)
├── .chezmoiignore               # Platform-conditional file exclusions
├── .chezmoiremove               # Files to remove from target
├── .chezmoitemplates/
│   ├── dsc/                     # DSC documents and their per-concern shards
│   └── ...                      # Other reusable Go templates (VS Code settings, etc.)
├── .chezmoiscripts/
│   ├── windows/                 # PowerShell scripts (run on Windows)
│   ├── linux/                   # Shell scripts (run on Linux/WSL)
│   ├── darwin/                  # Shell scripts (run on macOS)
│   └── android/                 # Shell scripts (run on Termux)
├── dot_gitconfig.tmpl            # Git config (aliases, core, delta, merge, push, etc.)
├── dot_config/
│   ├── AGENTS.md.tmpl            # User-level agent preferences (source of truth)
│   ├── Code/                    # VS Code settings (Windows-only, modify script)
│   ├── wezterm/                 # WezTerm config (Lua)
│   ├── powershell/              # Canonical PowerShell profile + profile.d/ parts (all OSes)
│   ├── private_git/             # Git config: global ignore (`ignore`) + GPG wrapper
│   └── private_starship.toml    # Starship prompt
├── dot_claude/
│   ├── CLAUDE.md.tmpl            # References dot_config/AGENTS.md.tmpl
│   └── settings.json.tmpl       # Auto-allow permissions + status line
├── dot_copilot/                 # GitHub Copilot instructions (references AGENTS.md)
├── private_dot_vim/             # Vim config, plugins, after-plugin overrides
├── private_dot_ssh/             # SSH config
├── winget.yaml.tmpl             # Windows package/config manifest (DSC)
└── AppData/                     # Windows-specific app configs
    ├── Local/Packages/Microsoft.WindowsTerminal_*/LocalState/
    │   └── settings.json.tmpl   # Windows Terminal settings
    └── Roaming/                 # VS Code, KDiff3, GPG, etc.
```

## Platform-Conditional Targets

Many source files are excluded on certain OSes via `.chezmoiignore`. Before running
`chezmoi apply <target>`, verify the target is managed on the current platform —
unmanaged targets will error. Use `chezmoi managed` or check `.chezmoiignore`.

Key exclusions (see `.chezmoiignore` for the full set):

| Files                                   | Managed on             | Excluded on             |
| --------------------------------------- | ---------------------- | ----------------------- |
| `.bash*`, `.blerc`, `.profile`, `*.sh*` | linux, darwin, android | windows                 |
| `.config/powershell/`                   | linux, darwin, windows | android                 |
| `.config/Code/`                         | linux, darwin          | windows, android        |
| `.config/wezterm/`                      | darwin, windows        | linux, android          |
| `.gnupg/`                               | linux, darwin, android | windows                 |
| `.tmux*`                                | linux, darwin, android | windows                 |
| `AppData/`, `Documents/`, `*.bat*`      | windows                | linux, darwin, android  |
| `Library/`                              | darwin                 | windows, linux, android |
| `.termux/`                              | android                | windows, linux, darwin  |

Shared templates (`.chezmoitemplates/`) are **not** deployed directly — they are
included by platform-specific targets. For example, `vscode_settings.json` is
consumed by the per-OS VS Code `modify_settings` targets on Linux, macOS, and
Windows. When editing a shared template, deploy the target(s) that exist on the
current OS.

The PowerShell profile takes a different approach: rather than two targets
re-including one shared template, `dot_config/powershell/` is the single
canonical profile (deployed on every OS, since `~/.config/powershell` is a valid
chezmoi target everywhere). On Windows, the `readonly_Documents/PowerShell` stub
just dot-sources it, because that is the only profile path PowerShell auto-loads
on Windows. See [`docs/powershell.md`](docs/powershell.md).

## Platform-Specific Scripting

Scripts under `.chezmoiscripts/` are platform-gated via `.chezmoiignore`. Each platform
directory is excluded on non-matching OSes. Use the template variables above for finer-grained
conditionals within a script (e.g., WSL vs. native Linux, personal vs. ewn).

chezmoi runs each phase's scripts in name order, and reads a script's phase
from an attribute followed by an underscore: `run_onchange_before.sh` is an
ordinary script named `before.sh`, not a before-script. So every script's name
carries a two-digit prefix for its role, the same on every OS:

| Phase  | Prefix | Role                                                      |
| ------ | ------ | --------------------------------------------------------- |
| before | `10-`  | Install mise                                              |
| before | `20-`  | OS packages (`packages`, Windows `winget`)                |
| before | `30-`  | Build and install the repo's binaries                     |
| after  | `10-`  | Settings that need nothing from DSC                       |
| after  | `70-`  | The DSC admin runner                                      |
| after  | `80-`  | The DSC user runner                                       |
| after  | `90-`  | What needs the user runner's packages (Termux's services) |

Gaps of ten leave room for a script between two roles. Renaming a
`run_onchange_` script runs it again on every host.

## Template Render Lint

`scripts/lint-templates.sh` (the hk `render-templates` step) proves every
`*.tmpl` renders, skipping ones chezmoi ignores on the current OS/hosttype (via
`chezmoi ignored`). CI runs it natively per-OS plus, since android has no hosted
runner, in a Termux container (`pnpm exec gtb termux run build:ci`); see
`.github/workflows/pr.yml`.

`chezmoi ignored` realizes every `.chezmoiexternal` entry (downloading archives,
SSH-cloning repos) just to enumerate targets, which breaks the offline check on
fresh CI and in the container. chezmoi has no flag to suppress this, so
`home/.chezmoiexternal.yaml.tmpl` carries a `{{ if not (get . "lintSkipExternals") }}`
guard that the lint trips via `--override-data` on that one call. The
first-apply container test (`test/first-apply/`) trips it too, since the
container has no SSH key for the dev repos. **Do not remove it** — the
rationale is in both files' comments.

## Formatting

- UTF-8, 2-space indent, LF line endings, final newline, trim trailing whitespace.
- Exception: `*gitconfig*` files use tab indent (Git requires tabs).
- See `.editorconfig` for the canonical rules.

## Agent Skills

Skills follow the [Agent Skills](https://agentskills.io) standard. To add one,
add an entry in `home/.chezmoiexternal.yaml.tmpl` pointing to the skill's
archive — every supported tool picks it up automatically.

See [`docs/agent-config.md`](docs/agent-config.md) for the cross-tool deploy
path, Claude symlink redirect, and pinning conventions.

## Global pnpm Packages

Global pnpm package versions are centralized in the `globals` catalog of
`pnpm-workspace.yaml` at the repo root. The DSC user document installs them
through the `home/.chezmoitemplates/dsc/user/pnpm-globals.yaml` shard, which
names each OS's packages and resolves their versions against that catalog.

To add a new package:

1. Add the package and pinned version to the `globals` catalog in
   `pnpm-workspace.yaml`.
1. Add the package name to the shard's list for each OS that takes it. A
   step that has to follow it, such as MCP registration, goes in a script of
   its own that doesn't need the package installed first.

See [`docs/pnpm-globals.md`](docs/pnpm-globals.md) for the shard and the
`pnpmfile.cjs` hook.

## Global mise Lockfile

A pin change in `home/dot_config/mise/conf.d/` needs
`home/dot_config/mise/mise.lock` and `locks/` relocked in the same commit. The
`lock-global-mise` hk step does it on commit; run `mise run lock:global` to
relock without committing.

On Termux, it warns that a new `pipx:` version's dependency graph is
unavailable and locks the version without one. Lock that tool from a Linux
host or container instead; see
[`docs/mise.md`](docs/mise.md#global-lockfile-on-termux).

## User-Level Agent Preferences

Project-agnostic agent preferences (coding style, git conventions, etc.) live in
`home/dot_config/AGENTS.md.tmpl`, the single source consumed by every supported
tool via per-tool wrappers. Do not duplicate those rules here.

See [`docs/agent-config.md`](docs/agent-config.md) for the wrapper map and how
the shared template fans out.
