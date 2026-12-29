# dsc-symlink

The symbolic-link [DSC v3](https://learn.microsoft.com/powershell/dsc/overview) resources, which share this crate's `link` module for writing links atomically and, on Windows, choosing a file or directory link. How documents, runners and repo-built resources fit together is in [docs/dsc.md](https://github.com/gtbuchanan/dotfiles/blob/main/docs/dsc.md#repo-resources).

| Resource               | Binary             | Reference                                                  |
| ---------------------- | ------------------ | ---------------------------------------------------------- |
| `Dotfiles/Symlink`     | `dsc-symlink`      | [One link pointing at a target](docs/symlink.md)           |
| `Dotfiles/SymlinkList` | `dsc-symlink-list` | [A directory of links into a source](docs/symlink-list.md) |

## Manifests and binaries

Each binary has a manifest named after it with `.dsc.resource.json`. `install:binaries` writes each beside its binary, and `dsc-apply` puts that directory on the PATH it hands `dsc`. The command-line contract comes from `dotfiles-dsc-resource`.

Each binary prints its manifest with `manifest`, generating the embedded schema from its `Instance` struct, in `src/instance.rs` for `dsc-symlink` and `src/list/instance.rs` for `dsc-symlink-list`, so the structs' doc comments are the properties' descriptions. `tests/snapshots/` holds what each prints. The structs reject unknown properties.

## Platform behavior

Both manage links on Unix and Windows. Windows creates them without elevation only under Developer Mode. Every OS installs both binaries.
