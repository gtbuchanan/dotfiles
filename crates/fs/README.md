# dotfiles-fs

A library of filesystem conventions for writing files safely.

`replace(path, contents)` writes a file atomically: it writes a temporary file beside `path`, then renames it into place, so a reader sees the previous file or the new one, never half of one. The temporary file has a random name and is created exclusively, so a file or symlink planted ahead of time is never written through; on unix it is readable by its owner alone. A failed write removes it.
