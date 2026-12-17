# pnpm Globals

Global pnpm packages installed across machines have pinned versions in the
`globals` catalog of [`pnpm-workspace.yaml`](../pnpm-workspace.yaml) at the repo
root. The DSC user document installs them on Windows, macOS and Termux; Linux
takes none.

## File Map

| File                                                                                                        | Role                                                                                         |
| ----------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------- |
| [`pnpmfile.cjs`](../packages/pnpm-globals/pnpmfile.cjs)                                                     | Global pnpm hooks ([patches](#the-pnpmfile-hook) undeclared or unresolvable deps in globals) |
| [`home/.chezmoitemplates/dsc/user/pnpm-globals.yaml`](../home/.chezmoitemplates/dsc/user/pnpm-globals.yaml) | The DSC shard: which globals each OS takes, and the `globalPackagesConfig` they're set with  |
| [`crates/dsc-pnpm-global/`](../crates/dsc-pnpm-global)                                                      | The [`Dotfiles/PnpmGlobal`](../crates/dsc-pnpm-global/README.md) resource the shard uses     |
| [`home/dot_bashrc.tmpl`](../home/dot_bashrc.tmpl)                                                           | `PNPM_HOME` and its `bin` on PATH for shells on macOS and Termux                             |
| [`pnpm-workspace.yaml`](../pnpm-workspace.yaml)                                                             | Pinned versions (`globals` catalog); Renovate-managed                                        |

## pnpm's Home Across OSes

The shard and the shell have to agree on pnpm's home, since the shard installs
into it and the shell runs what lands in its `bin`.

| OS            | pnpm's home           | Its `bin` on the shell's PATH                    |
| ------------- | --------------------- | ------------------------------------------------ |
| Windows       | `%LOCALAPPDATA%\pnpm` | The shard's `pnpmBinPath` entry on the user PATH |
| macOS, Termux | `~/.local/share/pnpm` | `.bashrc`, which also exports `PNPM_HOME`        |

Windows uses pnpm's default home, so nothing exports `PNPM_HOME` there. macOS's
default is under `~/Library`, which is why `.bashrc` names one.

On Windows the mise shard's `wrappersPath` stays ahead of pnpm's `bin` on the
user PATH, so a wrapper such as `bw` outranks a global of the same name for
processes that never activate mise.

## The pnpmfile Hook

Every global install loads
[`pnpmfile.cjs`](../packages/pnpm-globals/pnpmfile.cjs), whose
`readPackage` hook patches globals with broken manifests. The patches, and
why the file is shaped as it is, are in the
[`pnpm-globals` README](../packages/pnpm-globals/README.md#global-pnpmfile-patches).

## Adding a New Global Package

1. Add the package + pinned version to the `globals` catalog in
   [`pnpm-workspace.yaml`](../pnpm-workspace.yaml).
1. Add the name to the list of each OS that takes it in
   [`dsc/user/pnpm-globals.yaml`](../home/.chezmoitemplates/dsc/user/pnpm-globals.yaml).
1. If it needs a build or skill permission, add it to the shard's `config`.
1. If a step has to follow the install, such as registering an MCP server, put
   it in a script that doesn't need the package installed yet, since the user
   document runs after the scripts. `mcp-readonly-install` is one; see
   [`mcp.md`](mcp.md).

Renovate's pnpm-catalog support picks up version bumps and opens PRs.

## Retiring a Global Package

Dropping a name from the shard's list only stops managing it: the global stays
installed. To remove it from hosts that have it, also name it in the
`retiredPnpmGlobals` instance, whose `_exist: false` has the resource uninstall
each package listed there. Only Windows has that instance so far; another OS
gets one of its own the same way.
