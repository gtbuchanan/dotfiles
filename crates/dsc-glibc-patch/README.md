# dsc-glibc-patch

The `Dotfiles.Termux/GlibcPatch` [DSC v3](https://learn.microsoft.com/powershell/dsc/overview) resource. It keeps a glibc binary, such as pkl's Linux build, patched to run on Termux: its ELF interpreter pointed at glibc-runner's loader, as `grun -c` leaves it. A document lists it after the resource that installs the binary, since an update replaces the patched binary with an unpatched one. How documents, runners and repo-built resources fit together is in [docs/dsc.md](https://github.com/gtbuchanan/dotfiles/blob/main/docs/dsc.md#repo-resources).

## Manifest and binary

`dsc-glibc-patch manifest` prints the resource manifest, which names the binary as its executable. `install:binaries` writes it beside the binary, and `dsc-apply` puts that directory on the PATH it hands `dsc`. The command-line contract comes from `dotfiles-dsc-resource`.

The manifest's embedded schema is generated from the `Instance` struct in `src/instance.rs`, so the struct's doc comments are the properties' descriptions. `tests/snapshots/` holds what the binary prints. The struct rejects unknown properties. `set` declares `implementsPretest`: the binary runs `grun -c` only when the interpreter is another.

## Instance properties

1. `path` (required) is the binary.

`get` and `test` report `interpreter`, the one the binary names now, so a `set` that patches it shows as a change. `test` adds `_inDesiredState`.

## Patch rules

1. The binary is in its desired state when its ELF interpreter is glibc-runner's loader under the Termux prefix, `$PREFIX/glibc/lib/ld-linux-aarch64.so.1`. `grun -c` sets the RPATH beside it, so the interpreter stands for both.
1. A statically linked binary names no interpreter, and is an error rather than something to patch.
1. There is no `_exist`: a patch can't be undone short of reinstalling the binary.

## Platform behavior

The ELF reading works anywhere, but the loader is looked up under `TERMUX__PREFIX` or `PREFIX` and only aarch64's is known, so in practice it runs on Termux alone, which is the only OS that installs it. `grun` comes from glibc-runner, which the `claude-code-termux` package depends on.
