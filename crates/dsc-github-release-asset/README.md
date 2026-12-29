# dsc-github-release-asset

The `Dotfiles/GitHubReleaseAsset` [DSC v3](https://learn.microsoft.com/powershell/dsc/overview) resource. It keeps one GitHub release asset's archive extracted into a directory, at the build GitHub currently serves under its tag, for a program winget can't keep current, such as WezTerm's rolling nightly. How documents, runners and repo-built resources fit together is in [docs/dsc.md](https://github.com/gtbuchanan/dotfiles/blob/main/docs/dsc.md#repo-resources).

## Manifest and binary

`dsc-github-release-asset manifest` prints the resource manifest, which names the binary as its executable. `install:binaries` writes it beside the binary, and `dsc-apply` puts that directory on the PATH it hands `dsc`. The command-line contract comes from `dotfiles-dsc-resource`.

The manifest's embedded schema is generated from the `Instance` struct in `src/instance.rs`, so the struct's doc comments are the properties' descriptions. `tests/snapshots/` holds what the binary prints. The struct rejects unknown properties. `set` declares `handlesExist` and `implementsPretest`: the binary tests for itself and downloads only when the install is behind, and `_exist: false` removes the directory.

## Instance properties

1. `repo` (required) is the repository, as `owner/name`.
1. `tag` (required) is the release's tag. A rolling tag such as `nightly` is followed as its asset changes.
1. `asset` (required) is the asset's name: a zip or tarball, or a bare executable with `executable`.
1. `path` (required) is the directory to extract into. DSC's expression functions build it, such as `[path(envvar('LOCALAPPDATA'), 'Programs', 'WezTerm')]`.
1. `executable` installs the asset as it is, as an executable file of that name in `path`, rather than extract it. It can't be combined with `stripComponents`.
1. `stripComponents` drops that many leading components from each path in the archive, as tar's `--strip-components`. It defaults to 0.
1. `digest` pins the asset's sha256, as hex with or without GitHub's `sha256:` prefix. See [Pinned builds](#pinned-builds).
1. `requireImmutable` refuses a release GitHub doesn't report as immutable. It defaults to true, and a rolling tag such as WezTerm's `nightly` turns it off. A `digest` stands in for it.
1. `checkEvery` is how long GitHub's confirmation of a mutable release's build stands, as a duration such as `1d`. Without it, `set` asks GitHub on every run.
1. `_exist` defaults to true.

`get` and `test` also report `digest`, the sha256 of the installed asset, so a `set` that updates the build shows as a change. `test` adds `_inDesiredState`.

## Install record

The install directory holds a `.github-release-asset` file recording, as one line of JSON, the digest it was installed from, the tag, whether GitHub reported that release immutable, and when GitHub last confirmed the build. `test` reads the asset's digest from GitHub's releases API and compares the two, so it updates only when GitHub serves a new build. When the API can't be reached, an existing install counts as current, so an offline apply keeps it rather than failing.

An install from an immutable release of the instance's tag skips the API altogether: that release can't have changed, and Termux applies its document on every `chezmoi apply`, which would otherwise spend GitHub's 60 unauthenticated requests an hour on answers known in advance.

The API is asked with `GH_TOKEN`, or else `GITHUB_TOKEN`, when one is set, as gh looks them up; an empty one counts as unset. A token lifts the limit from an IP's 60 requests an hour, which hosts behind one shared address, such as CI runners, run out of. curl reads the header from its standard input, so the token stays out of every process's arguments.

A mutable release can change under its tag, so `set` asks about it again once `checkEvery` has passed since GitHub last confirmed the build, and records the new confirmation when the build still matches. `test` uses the confirmation but never records one, so it changes nothing on disk. A confirmation dated after the clock's current time counts as expired.

## Update rules

`set` downloads the asset, checks it against GitHub's digest, extracts it, and moves it into place as [`dotfiles-dsc-install`'s update rules](../dsc-install/README.md#update-rules) describe. The record is the file written last.

## Immutable releases

GitHub's digest proves the download is the asset GitHub serves, but not that the asset is the one the tag first published: a mutable release's assets can be replaced, and its tag moved. An immutable release allows neither, so pinning its tag pins the bytes. `requireImmutable` makes `test` and `set` fail on any other release rather than install from it.

## Pinned builds

A `digest` fixes the bytes a mutable release can't: `set` installs only an asset GitHub serves with that sha256 and fails on any other, so a replaced asset is refused rather than installed. Once the pinned build is installed, `test` and `set` don't ask GitHub, as with an immutable release, so `checkEvery` has nothing left to do. A `test` before then compares the install against the pin without asking GitHub either.

## Platform behavior

curl and tar come from System32 on Windows and from PATH elsewhere, for the reasons in [`dotfiles-dsc-install`](../dsc-install/README.md#platform-behavior). Every OS installs the binary.
