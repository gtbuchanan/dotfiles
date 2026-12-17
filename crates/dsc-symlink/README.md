# dsc-symlink

The `Dotfiles/Symlink` [DSC v3](https://learn.microsoft.com/powershell/dsc/overview) resource. It keeps one symbolic link pointing at a target, for a file that belongs outside `$HOME`, where chezmoi doesn't reach, but whose content chezmoi deploys inside it, such as Termux's ssh-agent start hook. How documents, runners and repo-built resources fit together is in [docs/dsc.md](https://github.com/gtbuchanan/dotfiles/blob/main/docs/dsc.md#repo-resources).

## Manifest and binary

`dsc-symlink.dsc.resource.json` is the resource manifest, and the binary is the executable it names. `install:binaries` installs both side by side, and `dsc-apply` puts that directory on the PATH it hands `dsc`. The command-line contract comes from `dotfiles-dsc-resource`.

The manifest's embedded schema and the `Instance` struct in `src/main.rs` describe the same properties, so a change to one needs the other. The struct rejects unknown properties. `set` declares `handlesExist` and `implementsPretest`: the binary writes the link only when it is missing or points elsewhere, and `_exist: false` removes it.

## Instance properties

1. `path` (required) is the link. DSC's expression functions build it, such as `[path(envvar('PREFIX'), 'etc', 'ssh', 'start_agent.sh')]`. `set` creates its directory.
1. `target` (required) is what the link points to, written as given. Targets compare as stored, unresolved, so a relative target stays relative.
1. `_exist` defaults to true.

`get` and `test` report the link's own target when the path holds a link. `test` adds `_inDesiredState`.

## Write rules

1. `set` writes the new link beside the path and renames it over the path, so the path holds the old link or the new one at every moment.
1. A regular file at the path is replaced, as `ln -sf` would. A directory there is an error, and is left alone.
1. `_exist: false` removes a link at the path and leaves anything that isn't a link.

## Platform behavior

The link calls exist on Unix only. Elsewhere the crate builds, and every operation fails with an error saying so. Only Termux installs the binary so far.
