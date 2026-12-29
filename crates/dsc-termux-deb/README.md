# dsc-termux-deb

The `Dotfiles.Termux/Deb` [DSC v3](https://learn.microsoft.com/powershell/dsc/overview) resource. It keeps one package installed from a local `.deb` at a pinned version, for a package no repository carries, such as a project's release asset. How documents, runners and repo-built resources fit together is in [docs/dsc.md](https://github.com/gtbuchanan/dotfiles/blob/main/docs/dsc.md#repo-resources).

## Manifest and binary

`dsc-termux-deb manifest` prints the resource manifest, which names the binary as its executable. `install:binaries` writes it beside the binary, and `dsc-apply` puts that directory on the PATH it hands `dsc`. The command-line contract comes from `dotfiles-dsc-resource`.

The manifest's embedded schema is generated from the `Instance` struct in `src/instance.rs`, so the struct's doc comments are the properties' descriptions. `tests/snapshots/` holds what the binary prints. The struct rejects unknown properties. `set` declares `implementsPretest`: it runs apt only when the installed version differs.

## Instance properties

1. `package` (required) is the package the `.deb` installs, as dpkg names it.
1. `version` (required) is the version the `.deb` installs, as dpkg reports it.
1. `path` (required) is the `.deb`, as an absolute path, since apt-get would read the working directory into a relative one. Another resource, such as `Dotfiles/GitHubReleaseAsset`, puts it there, so the instance `dependsOn` that one.

`get` and `test` report `installed`, the version dpkg reports now, and leave it out when the package isn't installed and configured. A held package counts as installed. `test` adds `_inDesiredState`, true when `installed` is `version`. Neither reads the `.deb`, so they work before it is downloaded.

## Install rules

1. `set` runs `apt-get update`, then `apt-get install -y --allow-downgrades` on the `.deb`, only when the installed version differs, so apt resolves the package's dependencies from the configured repositories. The update keeps a dependency's listed version one the mirror still serves, since nothing else refreshes the lists once every dependency is installed.
1. A conffile edited by hand keeps the edit (`--force-confold`), since dpkg's prompt about it would otherwise stop the install with nobody to answer it. A dependency from another repository, such as `glibc-runner` from glibc-repo, needs a `Dotfiles.Termux/Package` instance for it, with `dependsOn` naming that instance.
1. A `.deb` whose version isn't `version` fails `set` once apt has run, so a pin that disagrees with its `.deb` fails the first apply instead of reinstalling on every one.
1. There is no `_exist`: removing a package is left to a person.

## Platform behavior

It runs `dpkg-query` and `apt-get`, so it works on Termux alone, which is the only OS that installs it.
