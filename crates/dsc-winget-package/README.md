# dsc-winget-package

The `Dotfiles/WinGetPackage` [DSC v3](https://learn.microsoft.com/powershell/dsc/overview) resource. It keeps a list of winget packages installed, or uninstalled. How documents, runners and repo-built resources fit together is in [docs/dsc.md](https://github.com/gtbuchanan/dotfiles/blob/main/docs/dsc.md#repo-resources).

## Manifest and binary

`dsc-winget-package manifest` prints the resource manifest, which names the binary as its executable. `install:binaries` writes it beside the binary on Windows, and `dsc-apply` puts that directory on the PATH it hands `dsc`. The command-line contract comes from `dotfiles-dsc-resource`.

The manifest's embedded schema is generated from the `Instance` struct in `src/instance.rs`, so the struct's doc comments are the properties' descriptions. `tests/snapshots/` holds what the binary prints. The struct rejects unknown properties. `set` declares `handlesExist` and `implementsPretest`, so dsc runs it on every apply without a `test` first: it runs winget to install only when a package is missing, and to uninstall only when a package of an instance with `_exist: false` is installed.

The schema names `_exist` and `_inDesiredState` by the `$ref`s DSC's manifest schema requires, and bundles the schemas they name under `$defs`, since dsc can't resolve its own canonical schemas yet ([PowerShell/DSC#1033](https://github.com/PowerShell/DSC/issues/1033)).

## Instance properties

1. `packages` (required) is the list of packages, each its ID as winget names it in `source`, or `{"id": "<id>", "version": "<version>"}` to install a missing package at that version. The object takes no other key, so an option the resource doesn't implement fails rather than being ignored.
1. `source` defaults to `winget`. A Store package takes `msstore`, in an instance of its own.
1. `_exist` defaults to true. `false` keeps every package of the list uninstalled.

`get` and `test` report `missing`, the packages not installed now, so a `set` that installs any shows as a change. Where `_exist` is false they report `present`, the packages installed now, and `_exist` false only once none is. `test` adds `_inDesiredState`.

## Package checks

`Microsoft.WinGet/Package` costs about 1.4 s for each package it checks, so a list of eighty would take two minutes. This resource asks winget once for the whole list where it can:

1. For the `winget` source, one `winget export` lists the installed packages, a few seconds whatever their number. A package it lists under the ID an instance names is installed.
1. Any other package is asked after with `winget list --id <id> --exact --source <source>`, which exits 0 when the package is installed and `0x8A150014` when it isn't. An export names a package under the ID winget matched it to, which can differ from the ID a document names (`OpenJS.NodeJS.LTS` installed as `OpenJS.NodeJS.24`), and lists no Store package at all, so a miss there proves nothing until winget is asked.
1. Where the export fails or writes what the resource can't read, every package is asked after the second way.

IDs match without regard to case, as winget matches them, and one listed twice in different casings counts once.

## Package rules

1. `set` installs the missing packages through one `winget import --no-upgrade`, accepting the package and source agreements, with interactivity off, then checks again. The import file names the source by the `Name`, `Argument`, `Identifier` and `Type` its schema requires, read from `winget source export`. Without `--ignore-versions`, a pinned package installs at its version.
1. Where `_exist` is false, `set` runs `winget uninstall --id <id> --exact --source <source> --silent` for each package installed, since import has no counterpart that removes.
1. An installed package is left at whatever version it has, pinned or not: the resource never upgrades or downgrades one, and leaves the install scope to winget.
1. A package no instance names stays as a person left it.
1. An installer that needs elevation raises UAC itself or through winget, so a `set` that installs one waits for someone to answer the prompt.

## Platform behavior

winget runs by bare name, since it is an app execution alias the OS resolves where a file lookup may not. `install:binaries` builds the resource on Windows alone.
