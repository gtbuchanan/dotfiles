# dsc-termux-package

The `Dotfiles.Termux/Package` [DSC v3](https://learn.microsoft.com/powershell/dsc/overview) resource. It keeps a list of Termux packages installed, so a shard can declare the packages its tools need beside them. How documents, runners and repo-built resources fit together is in [docs/dsc.md](https://github.com/gtbuchanan/dotfiles/blob/main/docs/dsc.md#repo-resources).

## Manifest and binary

`dsc-termux-package manifest` prints the resource manifest, which names the binary as its executable. `install:binaries` writes it beside the binary, and `dsc-apply` puts that directory on the PATH it hands `dsc`. The command-line contract comes from `dotfiles-dsc-resource`.

The manifest's embedded schema is generated from the `Instance` struct in `src/instance.rs`, so the struct's doc comments are the properties' descriptions. `tests/snapshots/` holds what the binary prints. The struct rejects unknown properties. `set` declares `implementsPretest`: it runs `pkg` only when a package is missing.

## Instance properties

1. `packages` (required) is the list to keep installed.

`get` and `test` report `missing`, the packages of the list not installed now, so a `set` that installs them shows as a change. `test` adds `_inDesiredState`.

## Package rules

1. One `dpkg-query` checks the whole list, and a package counts as installed only when dpkg reports it installed and configured. Starting a process costs most of a check, so a list per instance costs about what one package does, where an instance per package would cost that much each.
1. `set` installs only the missing packages, in one `pkg install -y`. It never upgrades a package already installed; `pkg upgrade` does that.
1. There is no `_exist`: removing a package another tool may still need is left to a person.
1. A package from another repository, such as `libicu-glibc` from glibc-repo, needs an instance for that repository's package, such as `glibc-repo`, with `dependsOn` naming it.

## Platform behavior

It runs `dpkg-query` and `pkg`, so it works on Termux alone, which is the only OS that installs it.
