# dsc-download

The `Dotfiles/Download` [DSC v3](https://learn.microsoft.com/powershell/dsc/overview) resource. It keeps one download, from any URL, installed into a directory, for a program published outside GitHub's releases, such as Gitea's CLI on gitea.com. A GitHub release is better served by [`Dotfiles/GitHubReleaseAsset`](../dsc-github-release-asset/README.md), which can follow a rolling tag. How documents, runners and repo-built resources fit together is in [docs/dsc.md](https://github.com/gtbuchanan/dotfiles/blob/main/docs/dsc.md#repo-resources).

## Manifest and binary

`dsc-download manifest` prints the resource manifest, which names the binary as its executable. `install:binaries` writes it beside the binary, and `dsc-apply` puts that directory on the PATH it hands `dsc`. The command-line contract comes from `dotfiles-dsc-resource`.

The manifest's embedded schema is generated from the `Instance` struct in `src/instance.rs`, so the struct's doc comments are the properties' descriptions. `tests/snapshots/` holds what the binary prints. The struct rejects unknown properties. `set` declares `handlesExist` and `implementsPretest`.

## Instance properties

1. `url` (required) is what to download. It names the version, so pinning it pins the install.
1. `path` (required) is the directory to install into.
1. `sha256` is the download's digest. Give it or `checksums`, not both.
1. `checksums` is the URL of a sums file that publishes the digest, such as a release's `checksums.txt`. The download is looked up by its file name, the last segment of `url`'s path. Lines take sha256sum's forms, `<hash>  <name>` and `<hash> *<name>`, with or without a `./` prefix, and the name must match whole.
1. `executable` installs the download as it is, as an executable file of that name in `path`, rather than extract it. It can't be combined with `stripComponents`.
1. `stripComponents` drops that many leading components from each path in the archive, as tar's `--strip-components`. It defaults to 0.
1. `_exist` defaults to true. `false` removes `path` if it holds a recorded download.

`get` and `test` also report `digest`, the sha256 of the installed download. `test` adds `_inDesiredState`.

## Install record

The install directory holds a `.download` file recording, as one line of JSON, the URL and the digest it was installed from. The install is current while the record names the instance's `url`, and its `sha256` when it gives one. `test` and a current `set` read only that file and never reach the network, so an apply costs nothing until the URL changes. A `checksums` file is fetched only by the `set` that downloads.

`set` checks the download against the digest, then moves it into place under [`dotfiles-dsc-install`'s update rules](../dsc-install/README.md#update-rules), recording it last.

## Platform behavior

Termux installs the binary. curl and tar come from PATH, or from System32 on Windows, for the reasons in [`dotfiles-dsc-install`](../dsc-install/README.md#platform-behavior).
