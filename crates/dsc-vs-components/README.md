# dsc-vs-components

The `Dotfiles.Windows/VSComponents` [DSC v3](https://learn.microsoft.com/powershell/dsc/overview) resource. It keeps a list of components installed in one Visual Studio installation, or uninstalled. How documents, runners and repo-built resources fit together is in [docs/dsc.md](https://github.com/gtbuchanan/dotfiles/blob/main/docs/dsc.md#repo-resources).

It replaces `Microsoft.VisualStudio.DSC/VSComponents`, a PowerShell resource that would run through DSC's adapter, which stalls for minutes per resource.

## Manifest and binary

`dsc-vs-components manifest` prints the resource manifest, which names the binary as its executable. `install:binaries` writes it beside the binary on Windows, and `dsc-apply` puts that directory on the PATH it hands `dsc`. The command-line contract comes from `dotfiles-dsc-resource`.

The manifest's embedded schema is generated from the `Instance` struct in `src/instance.rs`, so the struct's doc comments are the properties' descriptions. `tests/snapshots/` holds what the binary prints. The struct rejects unknown properties. `set` declares `handlesExist` and `implementsPretest`: it runs the installer to add only when a component is missing, and to remove only when a component of an instance with `_exist: false` is installed.

The schema names `_exist` and `_inDesiredState` by the `$ref`s DSC's manifest schema requires, and bundles the schemas they name under `$defs`, since dsc can't resolve its own canonical schemas yet ([PowerShell/DSC#1033](https://github.com/PowerShell/DSC/issues/1033)).

## Instance properties

1. `productId` (required) names the installation's product, such as `Microsoft.VisualStudio.Product.Community`.
1. `channelId` (required) names the channel it installs from, such as `VisualStudio.18.Release`.
1. `components` (required) is the list of component IDs.
1. `_exist` defaults to true. `false` keeps every component of the list uninstalled.

`get` and `test` report `missing`, the components not installed now, so a `set` that adds any shows as a change. Where `_exist` is false they report `present`, the components installed now, and `_exist` false only once none is. `test` adds `_inDesiredState`.

## Component rules

1. One `vswhere -all -include packages` run checks the whole list. `-all` keeps an installation an interrupted installer run left incomplete in the list. Every operation on one fails and asks for a repair, since its component list can't be trusted.
1. Component IDs match without regard to case, as the installer matches them.
1. At most one installation may match the product and channel, since nothing says which of two to change. The resource never installs Visual Studio itself, so where none matches, an instance that wants components fails, and one with `_exist: false` is in its desired state.
1. `set` adds every missing component in one `setup.exe modify --quiet --norestart` run, repeating `--add`, then checks again and fails if any is still missing.
1. Where `_exist` is false, `set` removes the components installed in one such run, repeating `--remove`. The installer also removes any component that depends on one removed, which `present` never reports, since it covers only the list.
1. List each component a build needs, rather than a workload: a workload's recommended components install only through `--includeRecommended`, which the resource never passes.
1. A component no instance names stays as a person left it.

## Platform behavior

It runs on Windows only, and both `vswhere.exe` and `setup.exe` come from `Microsoft Visual Studio\Installer` under `%ProgramFiles(x86)%`, where every Visual Studio install puts them. The installer needs elevation to modify an installation, so instances belong in the admin document. Exit code 3010 means the components are installed but take effect after a restart; `set` succeeds and reports a warning. Any other nonzero exit fails with what the installer printed, its stderr or else its stdout. Under `--quiet` it prints little, so the error also names its logs, the `dd_*.log` files in `%TEMP%`.
