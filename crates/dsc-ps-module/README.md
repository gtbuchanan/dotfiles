# dsc-ps-module

The `Dotfiles/PSModule` [DSC v3](https://learn.microsoft.com/powershell/dsc/overview) resource. It keeps a list of PowerShell modules installed for the current user, each at a pinned version, from a NuGet v2 feed such as the PowerShell Gallery. How documents, runners and repo-built resources fit together is in [docs/dsc.md](https://github.com/gtbuchanan/dotfiles/blob/main/docs/dsc.md#repo-resources).

## Manifest and binary

`dsc-ps-module manifest` prints the resource manifest, which names the binary as its executable. `install:binaries` writes it beside the binary, and `dsc-apply` puts that directory on the PATH it hands `dsc`. The command-line contract comes from `dotfiles-dsc-resource`.

The manifest's embedded schema is generated from the `Instance` struct in `src/instance.rs`, so the struct's doc comments are the properties' descriptions. `tests/snapshots/` holds what the binary prints. The struct rejects unknown properties. `set` declares `implementsPretest`: it installs only the modules missing.

## Instance properties

1. `modules` (required) is the list, each a `name`, cased as the feed publishes it, and the exact `version`.
1. `repository` is the name the install records give as the modules' source. It defaults to `PSGallery`.
1. `repositoryUri` is the feed the modules come from, which the records give as their source location. It defaults to `https://www.powershellgallery.com/api/v2`.

`get` and `test` report `missing`, the modules not installed from `repository` at their version now. `test` adds `_inDesiredState`.

## Install steps

`set` installs the missing modules in these steps:

1. For each, it reads the feed's entry for that version, `<repositoryUri>/Packages(Id='<name>',Version='<version>')`, for the SHA-512 the feed publishes and the modules it depends on.
1. It downloads the `.nupkg` from `<repositoryUri>/package/<name>/<version>` into a temporary directory and checks it against that digest.
1. One pwsh run registers the directory as a temporary repository, runs `Install-PSResource` for each module from it, and unregisters it.
1. It rewrites the source each install recorded, `Repository` and `RepositorySourceLocation` in `PSGetModuleInfo.xml`, from the temporary repository to `repository` and `repositoryUri`, so `Get-InstalledPSResource` and `Update-PSResource` see a module installed from the feed.

PSResourceGet does the install, so a module gets the layout and record `Install-PSResource` gives it; the resource only chooses where the package comes from. PSResourceGet refuses to point `PSGallery` at another location, which is why the source is rewritten afterwards rather than installed under its real name.

## Module rules

1. A module is installed while `<module root>/<name>/<version>/PSGetModuleInfo.xml` exists and names `repository`. `get` and `test` read only those files, so they start no pwsh and reach no network.
1. The module root is where `Install-PSResource -Scope CurrentUser` installs. On Windows that is `PowerShell\Modules` under the Documents known folder, which follows a redirection such as OneDrive's. Elsewhere it is `~/.local/share/powershell/Modules`: PSResourceGet ignores `XDG_DATA_HOME`. A `$PSUserContentPath` that moves the root isn't followed, since reading it would take a pwsh run.
1. A module whose feed entry names a dependency outside the modules missing is refused before anything downloads. `Install-PSResource` can resolve a dependency only from the temporary repository, which holds just those, so a dependency installed already is refused too. A module installed together with its dependencies is untried: none of the modules the documents install declares one.
1. An installed version is left alone, and so is any version or module no instance names.

## Platform behavior

It finds `pwsh` on PATH. curl downloads, as [`dotfiles-dsc-install`](../dsc-install/README.md#platform-behavior) describes.
