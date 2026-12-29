# dsc-file-purge

The `Dotfiles/FilePurge` [DSC v3](https://learn.microsoft.com/powershell/dsc/overview) resource. It keeps one directory free of files with one extension, such as the `.lnk` shortcuts installers leave on the desktop. How documents, runners and repo-built resources fit together is in [docs/dsc.md](https://github.com/gtbuchanan/dotfiles/blob/main/docs/dsc.md#repo-resources).

## Manifest and binary

`dsc-file-purge manifest` prints the resource manifest, which names the binary as its executable. `install:binaries` writes it beside the binary, and `dsc-apply` puts that directory on the PATH it hands `dsc`. The command-line contract comes from `dotfiles-dsc-resource`.

The manifest's embedded schema is generated from the `Instance` struct in `src/instance.rs`, so the struct's doc comments are the properties' descriptions. `tests/snapshots/` holds what the binary prints. The struct rejects unknown properties.

## Instance properties

1. `directory` (required) is the directory to purge. DSC's expression functions build it, such as `[path(envvar('PUBLIC'), 'Desktop')]`. A missing directory is in its desired state.
1. `extension` (required) is the extension of the files to delete, without its dot. It matches ignoring case.

`get` and `test` report `files`, the names of the matching files the directory holds, and `test` adds `_inDesiredState`, true when there are none. `set` deletes them. Subdirectories are never touched, whatever their names.

A file the system refuses to let `set` delete stays, and `set` reports it to `dsc` as a warning rather than failing: a refusal would otherwise fail every apply until someone fixed the permissions. The file stays in `files`, so `test` keeps reporting it. Any other error fails the resource.

## Platform behavior

The binary works through the standard library alone, so it builds on every OS, but only Windows installs it.
