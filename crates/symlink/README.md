# dotfiles-symlink

A library for symbolic links on disk.

`create(path, target)` writes the symlink beside `path` as `<path>.staged-symlink`, then renames it into place, so `path` never goes missing in between. It creates `path`'s directory and replaces a symlink or file there, but never a directory. `find` reports what sits at a path without following a symlink there, and `remove` removes a symlink and leaves anything else.

## Symlink kinds on Windows

Windows fixes whether a symlink is a file or directory symlink when it creates one, and a directory can't be opened through a file symlink. `create` takes the kind from the target, resolved against `path`'s directory as the symlink will resolve it, so a relative target such as `../.agents/skills` gets the kind of what it will point at rather than of whatever sits at that path relative to the working directory.
