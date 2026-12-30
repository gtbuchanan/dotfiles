# dsc-fs

The filesystem [DSC v3](https://learn.microsoft.com/powershell/dsc/overview) resources, bundled into one binary that runs each type under its own subcommand. The symlink resources write their symlinks through [`dotfiles-symlink`](../symlink/README.md). How documents, runners and repo-built resources fit together is in [docs/dsc.md](https://github.com/gtbuchanan/dotfiles/blob/main/docs/dsc.md#repo-resources).

| Resource               | Subcommand            | Reference                                                          |
| ---------------------- | --------------------- | ------------------------------------------------------------------ |
| `Dotfiles/FilePurge`   | `dsc-fs file-purge`   | [A directory free of files with one extension](docs/file-purge.md) |
| `Dotfiles/Symlink`     | `dsc-fs symlink`      | [One link pointing at a target](docs/symlink.md)                   |
| `Dotfiles/SymlinkList` | `dsc-fs symlink-list` | [A directory of links into a source](docs/symlink-list.md)         |

## Bundled manifest file

`dsc-fs manifest` prints `dsc-fs.dsc.manifests.json`, which holds every type's manifest and which dsc reads from 3.2 on. `install:binaries` writes it beside the binary, and `dsc-apply` puts that directory on the PATH it hands `dsc`. `tests/snapshots/` holds what it prints. The command-line contract comes from `dotfiles-dsc-resource`.

## Instance schemas

Each type's manifest embeds the schema generated from its `Instance` struct, in `src/file_purge/instance.rs`, `src/symlink/instance.rs` and `src/symlink_list/instance.rs`, so the structs' doc comments are the properties' descriptions. The structs reject unknown properties.

## Platform behavior

Every OS installs `dsc-fs`. The symlink resources manage links on Unix and Windows, and Windows creates them without elevation only under Developer Mode. `Dotfiles/FilePurge` works through the standard library alone, on every OS, though only the Windows document declares an instance.
