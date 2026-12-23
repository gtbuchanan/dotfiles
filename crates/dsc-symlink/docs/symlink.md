# Dotfiles/Symlink

Keeps one symbolic link pointing at a target, such as Termux's ssh-agent start hook or `~/.claude/skills`, or removes it.

Its properties and what `get` and `test` report are described by the schema embedded in [`dsc-symlink.dsc.resource.json`](../dsc-symlink.dsc.resource.json), which `dsc resource schema --resource Dotfiles/Symlink` prints.

## Example

```yaml
- name: claudeSkills
  type: Dotfiles/Symlink
  properties:
    path: "[path(envvar('HOME'), '.claude', 'skills')]"
    target: "[path('..', '.agents', 'skills')]"
```

## Write rules

1. `set` declares `implementsPretest` and `handlesExist`: it writes the link only when the path holds none or one pointing elsewhere, and `_exist: false` removes it.
1. Targets compare as stored, unresolved, so a relative target stays relative.
1. `set` creates the link's directory, writes the new link beside the path and renames it over the path, so the path holds the old link or the new one at every moment.
1. A regular file at the path is replaced, as `ln -sf` would. A directory there is an error, and is left alone.
1. Windows refuses to replace a file a running program was loaded from, such as a `claude.exe` that Claude's own updater left where the link belongs. `set` renames that file to `<path>.dsc-symlink-old`, which Windows allows, then links the path. Once the program stops, the next `set` deletes the old file.
1. `_exist: false` removes a link at the path and leaves anything that isn't a link.

## Link kinds on Windows

A Windows link is a file link or a directory link, fixed when it is created, and a directory can't be opened through a file link. `set` makes the kind match the target, resolving a relative one against the link's directory, and fails when the target doesn't exist rather than guess. `test` compares targets only, so it doesn't notice a link of the wrong kind that a tool other than this one made.
