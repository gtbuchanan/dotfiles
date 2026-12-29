# dsc-vscode-extension

The `Dotfiles/VSCodeExtension` [DSC v3](https://learn.microsoft.com/powershell/dsc/overview) resource. It keeps a list of VS Code extensions installed, or uninstalled. How documents, runners and repo-built resources fit together is in [docs/dsc.md](https://github.com/gtbuchanan/dotfiles/blob/main/docs/dsc.md#repo-resources).

## Manifest and binary

`dsc-vscode-extension manifest` prints the resource manifest, which names the binary as its executable. `install:binaries` writes it beside the binary, and `dsc-apply` puts that directory on the PATH it hands `dsc`. The command-line contract comes from `dotfiles-dsc-resource`.

The manifest's embedded schema is generated from the `Instance` struct in `src/instance.rs`, so the struct's doc comments are the properties' descriptions. `tests/snapshots/` holds what the binary prints. The struct rejects unknown properties. `set` declares `handlesExist` and `implementsPretest`: it runs `code` to install only when an extension is missing, and to uninstall only when an extension of an instance with `_exist: false` is installed.

The schema names `_exist` and `_inDesiredState` by the `$ref`s DSC's manifest schema requires, and bundles the schemas they name under `$defs`, since dsc can't resolve its own canonical schemas yet ([PowerShell/DSC#1033](https://github.com/PowerShell/DSC/issues/1033)).

## Instance properties

1. `extensions` (required) is the list of extension IDs, each `publisher.name`.
1. `_exist` defaults to true. `false` keeps every extension of the list uninstalled.

`get` and `test` report `missing`, the extensions not installed now, so a `set` that installs any shows as a change. Where `_exist` is false they report `present`, the extensions installed now, and `_exist` false only once none is. `test` adds `_inDesiredState`.

## Extension rules

1. One `code --list-extensions` checks the whole list, so a list per instance costs about what one extension does.
1. IDs match without regard to case, as VS Code matches them, and the schema refuses one listed twice in the same casing. One listed twice in different casings counts once.
1. `set` installs every missing extension in one `code` run, repeating `--install-extension` for each.
1. Where `_exist` is false, `set` uninstalls the extensions installed in one `code` run, repeating `--uninstall-extension`.
1. An installed extension is left at whatever version it has, and VS Code's own updates keep it current.
1. An extension no instance names stays as a person left it.

## Platform behavior

It finds `code` on PATH as `which` resolves it, so the `code.cmd` VS Code puts there serves on Windows. On Windows the registry's machine and user PATH count too, through `dotfiles-find-program`'s `find`, so a VS Code installed earlier in the same `dsc` run is found. Where `code` isn't on PATH, an instance with `_exist: false` is in its desired state, since VS Code holds no extensions, and any other instance fails. When `code` fails, the error carries its stderr, or its stdout where stderr is empty, since `code` reports some failures there.
