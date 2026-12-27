# dsc-mise-install

The `Dotfiles/MiseInstall` [DSC v3](https://learn.microsoft.com/powershell/dsc/overview) resource. It keeps every tool the global mise config pins installed, so a pin that a `conf.d` fragment adds, or a tool that goes missing, is installed on the next apply. How documents, runners and repo-built resources fit together is in [docs/dsc.md](https://github.com/gtbuchanan/dotfiles/blob/main/docs/dsc.md#repo-resources).

## Manifest and binary

`dsc-mise-install.dsc.resource.json` is the resource manifest, and the binary is the executable it names. `install:binaries` installs both side by side, and `dsc-apply` puts that directory on the PATH it hands `dsc`. The command-line contract comes from `dotfiles-dsc-resource`.

The manifest's embedded schema and the `Instance` struct in `src/instance.rs` describe the same properties, so a change to one needs the other. The struct rejects unknown properties. `set` declares `implementsPretest`: it runs the install only when something is missing.

## Instance properties

An instance takes none, since the pins are the global mise config's. One instance per document covers every tool.

`get` and `test` report `missing`, each pinned tool not installed, as `tool@version`, and empty when none is. `test` adds `_inDesiredState`, true when `missing` is empty.

## Install rules

1. mise runs from the home directory, so only the global config is in scope. Inside a project it would pull that project's whole toolchain.
1. `mise ls --missing --json` decides both whether anything is missing and what, so a second command can't disagree with it.
1. `set` runs `mise install` only when the listing names a tool, then lists again, and fails naming any tool still missing, such as a pin `mise install` skips.
1. A listing that fails, such as on a config mise can't read, fails the operation rather than reporting a state.
1. There is no `_exist`: an unpinned tool's install stays until something prunes it.

## Platform behavior

It runs `mise`, so it works wherever mise is installed, which is every OS this repo supports.
