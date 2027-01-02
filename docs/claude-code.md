# Claude Code

Claude Code's setup in this repo spans config (`settings.json` and
related templates), runtime fixes (ELF patching on Android), and a Windows-only notification → pane-focus
chain that lets desktop toasts switch focus into the right psmux pane.

## File Map

| File                                                                                                          | Role                                                                                                                                                                                                                                                                                                      |
| ------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [`crates/command-guard/`](../crates/command-guard/)                                                           | `PreToolUse` guard refusing the commands that print a vault secret or end PowerShell processes by name, built and installed as `~/.local/bin/deny-unsafe-commands` by the `install:binaries` mise task                                                                                                    |
| [`crates/statusline/`](../crates/statusline/)                                                                 | The [`statusline`](../crates/statusline/README.md) bar, built and installed as `~/.local/bin/statusline` by the `install:binaries` mise task; see [Claude Code Statusline Cost Segment](#claude-code-statusline-cost-segment)                                                                             |
| [`home/.chezmoitemplates/dsc/user/claude-code.yaml`](../home/.chezmoitemplates/dsc/user/claude-code.yaml)     | Claude Code install, plus its MCP servers ([`mcp.md`](mcp.md)) and plugins, through the DSC user document; see [Windows, macOS and Linux: Claude Code GitHub Release](#windows-macos-and-linux-claude-code-github-release) and [Android: claude-code-termux Package](#android-claude-code-termux-package) |
| [`home/dot_claude/CLAUDE.md.tmpl`](../home/dot_claude/CLAUDE.md.tmpl)                                         | Wrapper that includes shared user instructions + Claude-only sections                                                                                                                                                                                                                                     |
| [`home/dot_claude/focus-pane.ps1.tmpl`](../home/dot_claude/focus-pane.ps1.tmpl)                               | `claude-pane://` URL handler — switches psmux pane and brings WezTerm to front                                                                                                                                                                                                                            |
| [`home/dot_claude/notify-input.ps1.tmpl`](../home/dot_claude/notify-input.ps1.tmpl)                           | Notification hook handler — emits a BurntToast with a `Focus` button                                                                                                                                                                                                                                      |
| [`crates/pane-session/`](../crates/pane-session/)                                                             | [`pane-session`](../crates/pane-session/README.md) pairs a pane with the session started in it; see [Pane Session Resume](#pane-session-resume)                                                                                                                                                           |
| [`home/dot_claude/settings.json.tmpl`](../home/dot_claude/settings.json.tmpl)                                 | Claude config (auto-allow MCP tools, plugin enablement, hooks, env, statusLine)                                                                                                                                                                                                                           |
| [`home/.chezmoitemplates/dsc/user/claude-pane.yaml`](../home/.chezmoitemplates/dsc/user/claude-pane.yaml)     | `claude-pane://` URL-protocol registration (Windows)                                                                                                                                                                                                                                                      |
| [`home/.chezmoitemplates/dsc/user/claude-skills.yaml`](../home/.chezmoitemplates/dsc/user/claude-skills.yaml) | `~/.claude/skills` → `~/.agents/skills` (see [`agent-config.md`](agent-config.md))                                                                                                                                                                                                                        |

## Settings Drift

Claude Code rewrites `~/.claude/settings.json` at runtime — key
reordering, blank-line stripping, fields it sets itself.
Chezmoi sees drift on every apply, so this target needs a `--force`
re-apply whenever its template content changes; everything else
applies normally.

The template intentionally only auto-allows MCP readonly tools, not
built-in tools (Read, Glob, Grep, Agent). Built-ins have no path
restrictions, so auto-allowing them would widen the blast radius of
prompt injection.

## Claude Code Statusline Cost Segment

The statusline shows the session's spend only on hosts billed by usage, and
`settings.json.tmpl` decides whether to pass `--cost`. The
[`statusline` README](../crates/statusline/README.md#cost-segment-gate) says why
the flag is an argument.

## Windows: Plugins and LSP

The `claude-code` shard of the user DSC document installs Claude's
plugins and adds the `Piebald-AI/claude-code-lsps` marketplace they come
from, through the
[`Dscar.ClaudeCode/Marketplace`](https://github.com/dscar-rs/dscar/blob/main/crates/claude-code/docs/marketplace.md) and
[`Dscar.ClaudeCode/Plugin`](https://github.com/dscar-rs/dscar/blob/main/crates/claude-code/docs/plugin.md) resources.
Every OS gets coderabbit, Windows gets vtsls and vue-volar,
whose language servers only Windows installs, and every OS with `pwsh`
gets powershell-editor-services.

The settings template declares the marketplace and gates which plugins
are enabled. To retire a plugin or the marketplace, drop it from the
template and set `_exist: false` on its instance in the shard, in the same
change; otherwise each apply undoes the other.
`vscode-langservers` is intentionally **disabled** because it routes
`.js`/`.mjs` to eslint instead of vtsls — see
[issue #32912](https://github.com/anthropics/claude-code/issues/32912).

## Windows: Notification → Pane Focus

When Claude is idle or waiting for a permission prompt, this repo
surfaces a Windows toast notification with a `Focus` button that
switches the user's terminal directly to the right psmux pane. The
chain crosses several files:

```text
settings.json (Notification hook)
  → notify-input.ps1     (resolves the calling Claude's psmux pane,
                          emits BurntToast with a claude-pane:// URL)
  → claude-pane:// URL   (HKCU:\Software\Classes\claude-pane registered
                          by the claude-pane DSC shard —
                          *not* by any dot_claude/ file)
  → focus-pane.ps1       (switches psmux + foregrounds WezTerm)
```

The cross-file gotcha worth knowing: the URL-protocol registration
sits in the user DSC document's `claude-pane` shard, not next to
`focus-pane.ps1` itself. Each link in the chain
is self-documenting in its own file.

## Pane Session Resume

`claude --continue` resolves the most recent transcript for the working
directory: `~/.claude/projects/<slugified-cwd>/` holds one `.jsonl` per
session and records nothing about which pane produced it. Two panes open
on one repo therefore resume the same conversation, and whichever
resumes first becomes the "most recent" the other then picks up. `ccr`
resumes a pane's own conversation instead:

```text
settings.json (SessionStart hook)
  → pane-session claude --record   (writes session_id, the pane's directory
                                    and its id to
                                    ~/.claude/panes/<server>-<pane>.json)

ccr (bash_aliases, 10-functions.ps1)
  → pane-session claude --resolve  (prints the id recorded for this pane)
  → claude --resume <id>           (or --continue where nothing resolved)

settings.json (SessionEnd hook)
  → pane-session claude --forget   (deletes the record, if it still names
                                    the session that just ended)
```

One hook serves every platform because tmux and psmux both export
`TMUX_PANE` into the pane and child processes inherit it, which is also
why `ccr` exists in both shells.

`notify-input.ps1` resolves its pane the older way, walking the process
tree to a `#{pane_pid}`; reading `TMUX_PANE` would do the same job
without the `Win32_Process` query.

A successful `--record` or `--forget` also backgrounds a snapshot. See
[Layout Snapshot and Restore](tmux.md#layout-snapshot-and-restore) for what that
snapshot is for and how it comes back after a reboot.

## Windows, macOS and Linux: Claude Code GitHub Release

The `claude-code` shard of the DSC user document installs Claude Code from
[its GitHub release](https://github.com/anthropics/claude-code/releases) at
`claude_code_version` in [`home/.chezmoidata/claude-code.yaml`](../home/.chezmoidata/claude-code.yaml),
which Renovate bumps. Each release is immutable, so the tag pins the bytes.

1. `Dotfiles/GitHubReleaseAsset` extracts the OS's archive into
   `~/.local/share/claude-code/release`.
1. `Dscar.FileSystem/Symlink` links `~/.local/bin/claude` (`claude.exe` on Windows)
   to it, where Claude's own installer puts the binary. On Windows the link
   takes the Developer Mode the admin document turns on.

`settings.json` sets `DISABLE_UPDATES=1` in `env` on every OS, so neither the
background updater nor `claude update` can move the install off the pin
between applies. The legacy `autoUpdates: false` it replaced didn't: a native
install ignores it, so the updater swapped the link for a newer binary, which
the next apply then couldn't replace while a session held it open. Windows
used to take Claude Code from winget, which never upgraded it, and winget's
retired-packages list now uninstalls that copy.

## Android: claude-code-termux Package

Anthropic ships Claude Code as a bun-compiled glibc ELF with no
android-arm64 build, breaking the npm install path on Termux (see
[issue #50270](https://github.com/anthropics/claude-code/issues/50270)).
The [`claude-code-termux`](https://github.com/gtbuchanan/claude-code-termux)
apt package bypasses npm: it installs a compiled launcher that downloads the
linux-arm64 binary from Anthropic, patches its ELF interpreter to Termux's
glibc loader, and routes embedded-tool re-execs back through the launcher.
The LD_PRELOAD dance, the `CLAUDE_CODE_EXECPATH` patch, the `grun`
vs direct-exec trade-off, and the rpath trap all live in the package — see
its README and `bootstrap.sh` / `patch-execpath.py` for the rationale.

Both the launcher release and the Claude Code binary it fetches are
Renovate-pinned in [`home/.chezmoidata/claude-code.yaml`](../home/.chezmoidata/claude-code.yaml). chezmoi keeps ownership
of `settings.json` rather than letting the package manage it, so the Android
branches below remain the single source for those keys.

The `claude-code` shard of the DSC user document installs it on every apply:

1. A drop-in, `$PREFIX/etc/claude-code-termux.conf.d/50-dotfiles.conf`, pins
   the binary and sets `CLAUDE_CODE_SKIP_SETTINGS=1`. postinst reads it, so
   the first install already fetches the pinned binary.
1. `Dotfiles/GitHubReleaseAsset` downloads the pinned release's `.deb`,
   refusing a release that isn't immutable, and [`Dscar.Termux/Deb`](https://github.com/dscar-rs/dscar/blob/main/crates/termux/docs/deb.md)
   installs it when dpkg reports another version.
1. `ClaudeCodeTermux/Binary`, which the package ships, keeps the binary at
   its pin when only `claude_code_version` moves. dsc fails a document naming
   a type it can't find, so the shard adds this instance only once the
   package's manifest is in `$PREFIX/bin`. Until then the drop-in holds the
   pin.

The `settings.json` template sets `LD_PRELOAD` in `env` on Android, so
subprocesses get termux-exec, behind `libc++_shared.so`, which unrs-resolver
1.13's android binding needs. Its `DISABLE_UPDATES`, set on every OS, also
keeps Claude's updater from replacing the ELF-patched binary with a
stock build that won't exec.
