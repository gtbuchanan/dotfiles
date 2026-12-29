# dsc-app-alias

The `Dotfiles.Windows/AppExecutionAlias` [DSC v3](https://learn.microsoft.com/powershell/dsc/overview) resource. It keeps an app execution alias removed: the reparse point an app installs under `%LOCALAPPDATA%\Microsoft\WindowsApps` so its command runs from any `PATH`, and which shadows a command of the same name later on `PATH`, such as Windows Terminal's `wt.exe` over worktrunk's. How documents, runners and repo-built resources fit together is in [docs/dsc.md](https://github.com/gtbuchanan/dotfiles/blob/main/docs/dsc.md#repo-resources).

## Manifest and binary

`dsc-app-alias manifest` prints the resource manifest, which names the binary as its executable. `install:binaries` writes it beside the binary, and `dsc-apply` puts that directory on the PATH it hands `dsc`. The command-line contract comes from `dotfiles-dsc-resource`.

The manifest's embedded schema is generated from the `Instance` struct in `src/instance.rs`, so the struct's doc comments are the properties' descriptions. `tests/snapshots/` holds what the binary prints. The struct rejects unknown properties. `set` declares `handlesExist` and `implementsPretest`: the binary deletes the alias only when one is there.

## Instance properties

1. `name` (required) is the alias's file name, such as `wt.exe`. Windows keeps every alias in `Microsoft\WindowsApps` under `%LOCALAPPDATA%`, so the resource finds the folder itself, and a name that isn't one file name is an error.
1. `_exist` defaults to true. Documents set it to false.

`get` and `test` report `_exist` true only where an alias is in that folder. `test` adds `_inDesiredState`.

## Alias rules

1. Only a reparse point tagged `IO_REPARSE_TAG_APPEXECLINK` is an alias. Anything else under the name, such as a real executable, is left alone and counts as no alias.
1. The tag is read through `FindFirstFileW`, which reports it without opening the alias. Opening one fails for anything but the app launcher, which is why `Microsoft.Filesystem.File/Content` can't remove it: its `test` reads the file first and gets OS error 1920.
1. `_exist: true` on a path with no alias is an error. Only the app that owns an alias can install it.
1. An app's update can reinstall its alias, and nothing here notices until the document applies again.

## Platform behavior

Off Windows every operation fails, and only Windows installs the binary.
