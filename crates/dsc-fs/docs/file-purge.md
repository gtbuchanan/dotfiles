# Dotfiles/FilePurge

Keeps one directory free of files with one extension, such as the `.lnk` shortcuts installers leave on the desktop.

Its properties and what `get` and `test` report are described by the schema embedded in its manifest, which [the manifest's snapshot](../tests/snapshots/manifest__prints_every_bundled_types_manifest.snap) holds and `dsc resource schema --resource Dotfiles/FilePurge` prints.

## Example

```yaml
- name: userDesktopShortcuts
  type: Dotfiles/FilePurge
  properties:
    directory: "[path(envvar('USERPROFILE'), 'Desktop')]"
    extension: lnk
```

## Purge rules

1. `extension` matches ignoring case, and names the extension without its dot.
1. Only files directly in `directory` are deleted. Subdirectories are never touched, whatever their names.
1. A missing directory is in its desired state.
1. `get` and `test` report `files`, the names of the matching files, and `test` is in its desired state when there are none. `set` deletes them.

## Refused deletions

A file the system refuses to let `set` delete stays, and `set` reports it to `dsc` as a warning rather than failing: a refusal would otherwise fail every apply until someone fixed the permissions. The file stays in `files`, so `test` keeps reporting it. Any other error fails the resource.
