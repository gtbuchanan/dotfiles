# DSC v3

Machine configuration outside `$HOME` is moving from `winget configure` to
[DSC v3](https://learn.microsoft.com/powershell/dsc/overview) documents that
`dsc config set` applies directly. winget's own DSC processor spawns a `dsc`
process per resource, and each one repeats resource discovery, so the same
resources converge in seconds when `dsc` runs the document itself.

## File Map

| File                                                                                                                                                | Role                                                                                                                                               |
| --------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------- |
| [`home/.chezmoitemplates/dsc/admin.yaml`](../home/.chezmoitemplates/dsc/admin.yaml)                                                                 | The admin document: resources that need elevation, assembled from its shards                                                                       |
| [`home/.chezmoitemplates/dsc/admin/`](../home/.chezmoitemplates/dsc/admin)                                                                          | One shard per concern, such as `sshd.yaml`                                                                                                         |
| [`home/.chezmoitemplates/dsc/user.yaml`](../home/.chezmoitemplates/dsc/user.yaml)                                                                   | The user document: resources the user applies to their own account                                                                                 |
| [`home/.chezmoitemplates/dsc/user/`](../home/.chezmoitemplates/dsc/user)                                                                            | Its shards, one per concern                                                                                                                        |
| [`home/.chezmoitemplates/dsc/shared/`](../home/.chezmoitemplates/dsc/shared)                                                                        | Resources that shards in both documents include                                                                                                    |
| [`home/.chezmoiscripts/windows/run_onchange_after_70-dsc-admin.ps1.tmpl`](../home/.chezmoiscripts/windows/run_onchange_after_70-dsc-admin.ps1.tmpl) | Windows admin runner: the admin document through sudo                                                                                              |
| [`home/.chezmoiscripts/windows/run_after_80-dsc-user.ps1.tmpl`](../home/.chezmoiscripts/windows/run_after_80-dsc-user.ps1.tmpl)                     | Windows user runner: the user document, unelevated                                                                                                 |
| [`home/.chezmoiscripts/darwin/run_onchange_after_70-dsc-admin.sh.tmpl`](../home/.chezmoiscripts/darwin/run_onchange_after_70-dsc-admin.sh.tmpl)     | macOS admin runner: the same, with one password prompt                                                                                             |
| [`home/.chezmoiscripts/darwin/run_after_80-dsc-user.sh.tmpl`](../home/.chezmoiscripts/darwin/run_after_80-dsc-user.sh.tmpl)                         | macOS user runner                                                                                                                                  |
| [`home/.chezmoiscripts/linux/run_after_80-dsc-user.sh.tmpl`](../home/.chezmoiscripts/linux/run_after_80-dsc-user.sh.tmpl)                           | Linux runner: the user document alone                                                                                                              |
| [`home/.chezmoiscripts/android/run_after_80-dsc-user.sh.tmpl`](../home/.chezmoiscripts/android/run_after_80-dsc-user.sh.tmpl)                       | Termux runner: the user document alone                                                                                                             |
| [`home/.chezmoitemplates/dsc-user-apply`](../home/.chezmoitemplates/dsc-user-apply)                                                                 | The body of every bash user runner                                                                                                                 |
| [`home/dot_config/mise/conf.d/dsc.toml`](../home/dot_config/mise/conf.d/dsc.toml)                                                                   | The `dsc` pin, and why it is a preview                                                                                                             |
| [`crates/dsc-apply/`](../crates/dsc-apply)                                                                                                          | [`dsc-apply`](../crates/dsc-apply/README.md) applies each document in one process                                                                  |
| [`crates/dsc-resource/`](../crates/dsc-resource)                                                                                                    | The [command-line contract](../crates/dsc-resource/README.md) the repo's resources share                                                           |
| [`crates/find-program/`](../crates/find-program)                                                                                                    | [Finding a program](../crates/find-program/README.md) a resource runs, on the registry's PATH too                                                  |
| [`crates/dsc-app-alias/`](../crates/dsc-app-alias)                                                                                                  | The [`Dotfiles.Windows/AppExecutionAlias`](../crates/dsc-app-alias/README.md) resource                                                             |
| [`crates/dsc-path-entry/`](../crates/dsc-path-entry)                                                                                                | The [`Dotfiles.Windows/PathEntry`](../crates/dsc-path-entry/README.md) resource                                                                    |
| [`crates/win-env/`](../crates/win-env)                                                                                                              | The [registry environment variables](../crates/win-env/README.md) it reads and writes                                                              |
| [`crates/dsc-claude-mcp-server/`](../crates/dsc-claude-mcp-server)                                                                                  | The [`Dotfiles/ClaudeMcpServer`](../crates/dsc-claude-mcp-server/README.md) resource                                                               |
| [`crates/dsc-claude-plugin/`](../crates/dsc-claude-plugin)                                                                                          | The [`Dotfiles/ClaudeMarketplace` and `Dotfiles/ClaudePlugin`](../crates/dsc-claude-plugin/README.md) resources                                    |
| [`crates/dsc-pnpm-global/`](../crates/dsc-pnpm-global)                                                                                              | The [`Dotfiles/PnpmGlobal`](../crates/dsc-pnpm-global/README.md) resource                                                                          |
| [`crates/dsc-mise-install/`](../crates/dsc-mise-install)                                                                                            | The [`Dotfiles/MiseInstall`](../crates/dsc-mise-install/README.md) resource                                                                        |
| [`crates/dsc-ps-module/`](../crates/dsc-ps-module)                                                                                                  | The [`Dotfiles/PSModule`](../crates/dsc-ps-module/README.md) resource                                                                              |
| [`crates/dsc-download/`](../crates/dsc-download)                                                                                                    | The [`Dotfiles/Download`](../crates/dsc-download/README.md) resource                                                                               |
| [`crates/dsc-file-purge/`](../crates/dsc-file-purge)                                                                                                | The [`Dotfiles/FilePurge`](../crates/dsc-file-purge/README.md) resource                                                                            |
| [`crates/dsc-font/`](../crates/dsc-font)                                                                                                            | The [`Dotfiles/Font`](../crates/dsc-font/README.md) resource                                                                                       |
| [`crates/dsc-github-release-asset/`](../crates/dsc-github-release-asset)                                                                            | The [`Dotfiles/GitHubReleaseAsset`](../crates/dsc-github-release-asset/README.md) resource                                                         |
| [`crates/dsc-install/`](../crates/dsc-install)                                                                                                      | The [download, unpack and swap](../crates/dsc-install/README.md) the two share                                                                     |
| [`crates/dsc-list/`](../crates/dsc-list)                                                                                                            | The [list difference](../crates/dsc-list/README.md) the list resources share                                                                       |
| [`crates/dsc-glibc-patch/`](../crates/dsc-glibc-patch)                                                                                              | The [`Dotfiles.Termux/GlibcPatch`](../crates/dsc-glibc-patch/README.md) resource                                                                   |
| [`crates/dsc-shortcut/`](../crates/dsc-shortcut)                                                                                                    | The [`Dotfiles.Windows/Shortcut`](../crates/dsc-shortcut/README.md) resource                                                                       |
| [`crates/dsc-symlink/`](../crates/dsc-symlink)                                                                                                      | The [`Dotfiles/Symlink`](../crates/dsc-symlink/docs/symlink.md) and [`Dotfiles/SymlinkList`](../crates/dsc-symlink/docs/symlink-list.md) resources |
| [`crates/symlink/`](../crates/symlink)                                                                                                              | The [symlink calls](../crates/symlink/README.md) the symlink resources and `Dotfiles/Font` share                                                   |
| [`crates/dsc-termux-deb/`](../crates/dsc-termux-deb)                                                                                                | The [`Dotfiles.Termux/Deb`](../crates/dsc-termux-deb/README.md) resource                                                                           |
| [`crates/dsc-termux-package/`](../crates/dsc-termux-package)                                                                                        | The [`Dotfiles.Termux/Package`](../crates/dsc-termux-package/README.md) resource                                                                   |
| [`crates/dsc-vs-components/`](../crates/dsc-vs-components)                                                                                          | The [`Dotfiles.Windows/VSComponents`](../crates/dsc-vs-components/README.md) resource                                                              |
| [`crates/dsc-vscode-extension/`](../crates/dsc-vscode-extension)                                                                                    | The [`Dotfiles/VSCodeExtension`](../crates/dsc-vscode-extension/README.md) resource                                                                |
| [`crates/dsc-winget-package/`](../crates/dsc-winget-package)                                                                                        | The [`Dotfiles/WinGetPackage`](../crates/dsc-winget-package/README.md) resource                                                                    |

## Documents by Privilege

Documents split by the privilege their resources need, not by OS. The admin
document holds what only an elevated process can apply, such as files under
`%ProgramData%`. The user document holds what the user applies to their own
account, such as user-scope environment variables, and the runners apply it
after the admin document, since what it configures can depend on what the
admin document installs. A shard every OS shares picks its paths per OS.

Each concern is a shard under `dsc/admin/` or `dsc/user/`, a fragment of
its document's `resources` list. Each document lists the shards each OS
takes, and renders an empty list for an OS that takes none. The shards are
joined before `dsc` sees them, so each document is still one `dsc` process
and one resource discovery, with `dependsOn` reaching across its shards, and
the admin document raises one elevation prompt. DSC's own
`Microsoft.DSC/Include` would run a nested `dsc` per included file, repeating
discovery for each.

A resource that one OS applies from the admin document and another from the
user document lives under `dsc/shared/`, and a shard in each includes it. On
Termux, for one, the user owns what elsewhere needs elevation.

`directives.securityContext: elevated` makes `dsc` refuse the admin document
from a process that is not elevated, before any resource runs, rather than
failing partway through. The user document's `restricted` refuses the reverse,
an elevated run, which on macOS and Linux would write into root's home.

## Windows Runner

Each document has its own runner, `run_onchange_after_70-dsc-admin.ps1.tmpl`
and `run_after_80-dsc-user.ps1.tmpl`, which renders it into itself. The admin
runner is `run_onchange_`, so it re-runs, and raises its UAC prompt, only when
its own document changes. The user runner runs unelevated, so it is
`run_after_` and applies on every apply: WezTerm's nightly picks up a new build
within a day of GitHub serving it, a setting Windows resets is put back, and a
package from the winget-packages shard that has gone missing is installed
again, raising UAC where its installer needs elevation. Their `70-` and `80-`
prefixes run both after the other after-scripts, the admin runner first. Each runner installs `dsc`'s mise pin itself on
a host that lacks it, through the `find-dsc` partial.

`dsc` cannot elevate itself, so the admin runner hands its document to `dsc-apply`
through `sudo`, which runs it in one elevated process. Inline sudo raises a
UAC prompt on every call and caches nothing, so `dsc-apply` does the rest of
the elevated work in the same process; its
[README](../crates/dsc-apply/README.md) covers what it does. It is a Rust
crate rather than a script so every OS's runner can share it, and
`install:binaries` builds it like the others.

Inline sudo is what `bootstrap.ps1` turns on before the first apply; the
runner stops with instructions on a host where it is off. It passes the real
`dsc.exe` from `mise which` rather than mise's shim, because `dsc` finds its
resources in its own directory and the elevated process has no other route to
it.

The user runner hands its document to `dsc-apply` directly, without `sudo`.
It adds mise's shims to its own `PATH` first, so resources that find a tool
there, such as pnpm, work on a new host's first apply: the document's own
`miseShimsPath` entry reaches only processes started after it. It then
appends whatever the machine and user `PATH` in the registry have gained
since chezmoi started, such as the directories of the packages
`winget configure` installed earlier in the same apply. A program the user
document itself installs, such as VS Code, lands in the registry after
`dsc` has started, so resources that run one find it through
`dotfiles-find-program`'s `find`, which falls back to the registry's
`PATH`. It passes `--hide powershell.exe`, which skips
the Appx discovery extension the user document has no use for; the
[`dsc-apply` README](../crates/dsc-apply/README.md#path-the-child-dsc-receives)
covers the trade.

## macOS Runner

The macOS runners work as the Windows ones do: each renders its document into
itself, and both run after the other after-scripts. The admin runner is
`run_onchange_`, so its password prompt comes only when its document changes,
and the user runner is `run_after_` and applies on every apply, which restores
anything that has drifted since; a no-op run reaches no network. The admin
runner makes one elevated call to `dsc-apply`, passing the real `dsc` from
`mise which` because the elevated process searches a reset `PATH`, and the
user runner applies its document without elevation. On a terminal that
elevated call is `sudo`, which asks for the password there.

The user runner's `dsc-user-apply` body, which Linux and Termux share,
appends mise's shims to its own `PATH`, as the Windows user runner does: the
shell running the apply has paths only for the tools mise had when it
started, so on a new host a tool the document's `miseInstall` installs, such
as pnpm, is reached through its shim.

An apply run by an agent has no terminal for sudo to read from, so there the
runner raises macOS's authorization dialog instead, through `osascript`'s
`do shell script ... with administrator privileges`. The dialog names the
command it is about to run. Two differences from sudo would otherwise break
it: `do shell script` hands root the caller's whole environment, which
`env -i` resets, and it drains the command's stderr only at exit, so dsc
blocks once its trace fills the pipe unless stderr goes to stdout.

The [`dsc-apply` README](../crates/dsc-apply/README.md#service-restarts-by-platform)
says why the macOS runner asks for no service restart.

## Linux Runner

Linux takes only the user document, through one runner that includes the same
`dsc-user-apply` body as the macOS user runner and runs after the other
after-scripts. Nothing on Linux needs elevation yet, so it has no
admin runner, which spares an apply a sudo prompt. The runner is `run_after_`,
as on macOS, so it applies on every apply. WSL runs the same runner.

## Termux Runner

Termux has no root, and the user owns everything under its prefix, including
the files other OSes keep behind elevation, such as `sshd_config`. So Termux
takes only the user document, and its one runner includes the same
`dsc-user-apply` body as the macOS user runner.

The runner is `run_after_` rather than `run_onchange_`, so it applies the
document on every apply. A Termux reinstall can wipe the prefix while `$HOME`
survives, and chezmoi's state in `$HOME` would then keep a `run_onchange_`
runner from restoring what the prefix lost. A no-op apply takes under a
second, and Termux has no elevation prompt to spare.

## Repo Resources

Where DSC ships no resource that fits, the repo builds its own as a crate,
installed by `install:binaries` beside `dsc-apply` with its
`*.dsc.resource.json` manifest, which the binary's `manifest` subcommand
prints. [`dsc-apply`](../crates/dsc-apply/README.md#path-the-child-dsc-receives)
puts their directory on the PATH it hands `dsc`. The File Map links each
resource's README.
