# MCP Servers

This repo registers MCP servers with the agent clients running on each
machine: Claude Code via `claude mcp add` calls in install scripts,
VS Code (Copilot) via a per-OS user `mcp.json` rendered from a shared
template, and GitHub Copilot CLI via a chezmoi-managed
`~/.copilot/mcp-config.json`. Currently provisioned on Windows and
Android only — Linux and macOS would need install scripts added.

## File Map

| File                                                                                                                                                                | Role                                                                   |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------- |
| [`home/.chezmoiscripts/android/run_onchange_after_claude-configure.sh`](../home/.chezmoiscripts/android/run_onchange_after_claude-configure.sh)                     | Android: HTTP MCP registrations (microsoft-learn)                      |
| [`home/.chezmoiscripts/android/run_onchange_after_mcp-readonly-install.sh.tmpl`](../home/.chezmoiscripts/android/run_onchange_after_mcp-readonly-install.sh.tmpl)   | Android: register `readonly-mcp` (stdio); `setsid` workaround          |
| [`home/.chezmoiscripts/windows/run_onchange_after_claude-configure.ps1.tmpl`](../home/.chezmoiscripts/windows/run_onchange_after_claude-configure.ps1.tmpl)         | Windows: HTTP MCP registrations (folded into Claude configure)         |
| [`home/.chezmoiscripts/windows/run_onchange_after_mcp-readonly-install.ps1.tmpl`](../home/.chezmoiscripts/windows/run_onchange_after_mcp-readonly-install.ps1.tmpl) | Windows: register `readonly-mcp` (stdio)                               |
| [`home/.chezmoitemplates/vscode_mcp.json`](../home/.chezmoitemplates/vscode_mcp.json)                                                                               | VS Code `servers` config, rendered into each OS's user `mcp.json`      |
| [`home/dot_claude/settings.json.tmpl`](../home/dot_claude/settings.json.tmpl)                                                                                       | Claude permissions `allow` list — explicitly enumerates every MCP tool |
| [`home/dot_config/powershell/profile.d/10-functions.ps1.tmpl`](../home/dot_config/powershell/profile.d/10-functions.ps1.tmpl)                                       | `copilot` wrapper re-passing each server as `--allow-tool` (Windows)   |
| [`home/dot_copilot/mcp-config.json`](../home/dot_copilot/mcp-config.json)                                                                                           | Copilot CLI `mcpServers` config (shared across OSes)                   |
| [`pnpm-workspace.yaml`](../pnpm-workspace.yaml)                                                                                                                     | `@readonly-mcp/server` pin (`globals` catalog)                         |

## Servers

### `readonly` (stdio)

The [readonly-mcp](https://github.com/readonly-mcp/readonly-mcp) server
exposes allowlisted read-only access to common CLI tools so agents can
inspect state without `Bash` permission prompts. See the upstream repo
for the current tool allowlist.

Installed on Windows and Termux by the pnpm-globals DSC shard, and
registered per client:

- **Claude**: each OS's `mcp-readonly-install` script registers the
  binary as a user-scope stdio MCP. It runs before the DSC user document
  installs the binary, which registration doesn't need.
- **VS Code**: a `servers.readonly` entry in the shared
  [`vscode_mcp.json`](../home/.chezmoitemplates/vscode_mcp.json) template, applied to every OS that deploys
  VS Code config.
- **Copilot CLI**: an `mcpServers.readonly` entry in
  [`home/dot_copilot/mcp-config.json`](../home/dot_copilot/mcp-config.json), deployed to
  `~/.copilot/mcp-config.json` on every OS.

The npm package `@readonly-mcp/server` is pinned in the `globals` catalog
of [`pnpm-workspace.yaml`](../pnpm-workspace.yaml). See
[`pnpm-globals.md`](pnpm-globals.md) for how catalog pins flow through the
shard.

### `microsoft-learn` (HTTP)

Microsoft's hosted HTTP MCP. Registered per client:

- **Claude**: each OS's `claude-configure` script registers the
  endpoint as a user-scope HTTP MCP.
- **VS Code**: a `servers.microsoft-learn` entry in the shared
  [`vscode_mcp.json`](../home/.chezmoitemplates/vscode_mcp.json) template.
- **Copilot CLI**: an `mcpServers.microsoft-learn` entry in
  [`home/dot_copilot/mcp-config.json`](../home/dot_copilot/mcp-config.json).

Being hosted, it needs no local install — the declarative clients pick
it up from a chezmoi apply with no binary to provision first.

## Cross-Tool Divergences

The clients have meaningfully different registration mechanisms:

- **Claude** registers imperatively — the install scripts shell out
  to `claude mcp add`. Permissions are enumerated explicitly in
  `settings.json` under `permissions.allow`; see
  [`claude-code.md`](claude-code.md) for why only MCP tools are
  auto-allowed and built-ins aren't.
- **VS Code** reads `servers` declaratively from a dedicated user
  `mcp.json`, whose path varies by OS: `%APPDATA%\Code\User\mcp.json`,
  `~/.config/Code/User/mcp.json`, or
  `~/Library/Application Support/Code/User/mcp.json`. Each of the three
  is a one-line target including the shared template, so a server is
  registered once. An `mcp` key in `settings.json` still works, but VS
  Code prompts to move it whenever it finds one, and accepting that
  prompt only drifts from the settings template until the next apply
  writes the key back — so the entries stay out of that template.
- **Copilot CLI** reads `mcpServers` declaratively from
  `~/.copilot/mcp-config.json`. `copilot mcp add` exists but only
  writes that same file, so chezmoi owns it directly and no install
  script is needed. The file is checked in verbatim rather than
  templated — nothing in it varies by host or OS.

This means the Claude install scripts need to run any time the set of
MCP servers changes, while VS Code and Copilot CLI follow immediately
from a chezmoi apply. The Claude scripts are gated by `run_onchange_*`
hashing, so they re-execute when the rendered registration command
changes.

Tool permissions diverge too. Claude auto-allows each MCP tool by name
in `permissions.allow`; Copilot CLI has no persistent equivalent, so a
`copilot` function in
[`10-functions.ps1.tmpl`](../home/dot_config/powershell/profile.d/10-functions.ps1.tmpl)
shadows the binary and re-passes the servers as launch flags, deriving
their names from `mcp-config.json` so registering one stays a one-file
change. The reasoning and the flag's variadic footgun are commented
there. It's PowerShell-only because Copilot CLI comes from winget, so
Windows is the only platform that has it.

## Gaps

- **Linux/macOS** have the VS Code and Copilot CLI registrations
  deployed but no `readonly-mcp` binary installed and no Claude
  registration script. If Claude or Copilot is used there, add an
  install script modeled on the Windows or Android version.
- **Codex** is configured by this repo (see
  [`agent-config.md`](agent-config.md)) but gets no MCP registration
  at all — it reads `~/.codex/config.toml`, which isn't managed here.
