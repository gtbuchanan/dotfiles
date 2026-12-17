# dsc-github-release-asset

The `Dotfiles/GitHubReleaseAsset` [DSC v3](https://learn.microsoft.com/powershell/dsc/overview) resource. It keeps one GitHub release asset's archive extracted into a directory, at the build GitHub currently serves under its tag, for a program winget can't keep current, such as WezTerm's rolling nightly. How documents, runners and repo-built resources fit together is in [docs/dsc.md](https://github.com/gtbuchanan/dotfiles/blob/main/docs/dsc.md#repo-resources).

## Manifest and binary

`dsc-github-release-asset.dsc.resource.json` is the resource manifest, and the binary is the executable it names. `install:binaries` installs both side by side, and `dsc-apply` puts that directory on the PATH it hands `dsc`. The command-line contract comes from `dotfiles-dsc-resource`.

The manifest's embedded schema and the `Instance` struct in `src/main.rs` describe the same properties, so a change to one needs the other. The struct rejects unknown properties. `set` declares `handlesExist` and `implementsPretest`: the binary tests for itself and downloads only when the install is behind, and `_exist: false` removes the directory.

## Instance properties

1. `repo` (required) is the repository, as `owner/name`.
1. `tag` (required) is the release's tag. A rolling tag such as `nightly` is followed as its asset changes.
1. `asset` (required) is the asset's name: a zip or tarball, or a bare executable with `executable`.
1. `path` (required) is the directory to extract into. DSC's expression functions build it, such as `[path(envvar('LOCALAPPDATA'), 'Programs', 'WezTerm')]`.
1. `executable` installs the asset as it is, as an executable file of that name in `path`, rather than extract it. It can't be combined with `stripComponents`.
1. `stripComponents` drops that many leading components from each path in the archive, as tar's `--strip-components`. It defaults to 0.
1. `requireImmutable` refuses a release GitHub doesn't report as immutable. It defaults to true, and a rolling tag such as WezTerm's `nightly` turns it off.
1. `checkEvery` is how long GitHub's confirmation of a mutable release's build stands, as a duration such as `1d`. Without it, `set` asks GitHub on every run.
1. `_exist` defaults to true.

`get` and `test` also report `digest`, the sha256 of the installed asset, so a `set` that updates the build shows as a change. `test` adds `_inDesiredState`.

## Install record

The install directory holds a `.github-release-asset` file recording, as one line of JSON, the digest it was installed from, the tag, whether GitHub reported that release immutable, and when GitHub last confirmed the build. `test` reads the asset's digest from GitHub's releases API and compares the two, so it updates only when GitHub serves a new build. When the API can't be reached, an existing install counts as current, so an offline apply keeps it rather than failing.

An install from an immutable release of the instance's tag skips the API altogether: that release can't have changed, and Termux applies its document on every `chezmoi apply`, which would otherwise spend GitHub's 60 unauthenticated requests an hour on answers known in advance. A file holding only a bare digest, as installs made before the JSON record do, is asked about as before.

A mutable release can change under its tag, so `set` asks about it again once `checkEvery` has passed since GitHub last confirmed the build, and records the new confirmation when the build still matches. `test` uses the confirmation but never records one, so it changes nothing on disk. A confirmation dated after the clock's current time counts as expired.

## Update rules

`set` downloads the asset beside the install directory, checks it against the digest, extracts it into a staging directory there, and moves each file into place:

1. Windows won't overwrite or delete an executable that is running, or a library one has loaded, but will rename either. Each file the new build replaces is renamed aside with an `.old` suffix first, then deleted if nothing holds it.
1. A file the new build no longer has is removed the same way.
1. The digest is recorded last, so an install that fails partway is retried by the next `set`.
1. Each `set` deletes the `.old` files earlier ones left behind once nothing holds them.

## Immutable releases

GitHub's digest proves the download is the asset GitHub serves, but not that the asset is the one the tag first published: a mutable release's assets can be replaced, and its tag moved. An immutable release allows neither, so pinning its tag pins the bytes. `requireImmutable` makes `test` and `set` fail on any other release rather than install from it.

## Platform behavior

curl downloads the asset and tar extracts it. On Windows both are the copies in System32, by full path: PATH can hold another tar, such as Git's GNU tar, which can't read a zip, and Windows' is bsdtar, which can. Elsewhere both come from PATH. Windows and Termux install the binary.
