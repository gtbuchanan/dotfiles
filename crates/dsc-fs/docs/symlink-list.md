# Dotfiles/SymlinkList

Keeps a directory holding one symbolic link per qualifying child of a source directory, such as the agent skills in a clone. It finds the children when it runs, so a child added to or removed from the source is linked or pruned on the next apply without a change to the document.

Its properties and what `get` and `test` report, `links`, `missing`, `stale` and `blocked`, are described by the schema embedded in its manifest, which [the manifest's snapshot](../tests/snapshots/manifest__prints_every_bundled_types_manifest.snap) holds and `dsc resource schema --resource Dotfiles/SymlinkList` prints.

## Example

```yaml
- name: agentSkills
  type: Dotfiles/SymlinkList
  properties:
    source: "[path(envvar('HOME'), 'code', 'gtbuchanan', 'skills', 'skills')]"
    path: "[path(envvar('HOME'), '.agents', 'skills')]"
    marker: SKILL.md
```

With `marker`, only a child directory holding that file is linked, so a directory in the source that isn't a skill gets no link. Without it, every child directory is.

## Ownership rules

1. A link in `path` is owned when its target is inside `source`. The resource replaces and removes only owned links, so links other tools made, such as mise's or pnpm's skills, stay.
1. Each link's target is the child's absolute path, written through the same atomic swap and Windows link kinds as [`Dotfiles/Symlink`](symlink.md#link-kinds-on-windows).
1. An owned link pointing at another child is repointed.
1. A file, a directory or a link outside `source` at a child's name is left alone, and `set` reports it to `dsc` as a warning.
1. Once `source` is gone, every owned link is stale, so `set` removes them all.

## Desired state

`test` reports the directory in its desired state when nothing is missing or stale. A blocked name doesn't count against it, since `set` can't change what holds it, and counting it would rerun `set` on every apply for nothing. `set` declares `implementsPretest`, so it touches the directory only when something is missing or stale.
