# dsc-shortcut

The `Dotfiles.Windows/Shortcut` [DSC v3](https://learn.microsoft.com/powershell/dsc/overview) resource. It keeps one shell link (`.lnk`) file pointing at a target, such as a Start menu entry, which Windows Search indexes, for a program installed without an installer to create one. How documents, runners and repo-built resources fit together is in [docs/dsc.md](https://github.com/gtbuchanan/dotfiles/blob/main/docs/dsc.md#repo-resources).

## Manifest and binary

`dsc-shortcut manifest` prints the resource manifest, which names the binary as its executable. `install:binaries` writes it beside the binary, and `dsc-apply` puts that directory on the PATH it hands `dsc`. The command-line contract comes from `dotfiles-dsc-resource`.

The manifest's embedded schema is generated from the `Instance` struct in `src/instance.rs`, so the struct's doc comments are the properties' descriptions. `tests/snapshots/` holds what the binary prints. The struct rejects unknown properties. `set` declares `handlesExist` and `implementsPretest`: the binary writes the link only when it is missing or points elsewhere, and `_exist: false` deletes it.

## Instance properties

1. `path` (required) is the link file, `.lnk` included. DSC's expression functions build it, such as `[path(envvar('APPDATA'), 'Microsoft', 'Windows', 'Start Menu', 'Programs', 'WezTerm.lnk')]`. `set` creates its directory.
1. `target` (required) is the file the link opens. Targets compare ignoring case.
1. `_exist` defaults to true.

`get` and `test` report the link's own target when it exists. `test` adds `_inDesiredState`.

## Platform behavior

The binary reads and writes links through the shell's `IShellLinkW`, so a link carries what Explorer writes. Off Windows every operation fails, and only Windows installs the binary.
