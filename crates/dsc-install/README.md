# dotfiles-dsc-install

A library for the repo's DSC resources that install a download into a directory, [`Dotfiles/GitHubReleaseAsset`](../dsc-github-release-asset/README.md) and [`Dotfiles/Download`](../dsc-download/README.md). Each resource decides what to install and keeps its own record format; `update` downloads the file, checks it against a sha256 or sha512 digest, unpacks it, and swaps it into the install directory.

## Update rules

The download and a staging directory sit beside the install directory, so moving files into it is a rename on the same volume. Each file moves into place under these rules:

1. Windows won't overwrite or delete an executable that is running, or a library one has loaded, but will rename either. Each file the new build replaces is renamed aside with an `.old` suffix first, then deleted if nothing holds it.
1. A file the previous install placed that the new build no longer has is removed the same way. Each install lists the files it placed in a `.files` file beside its record, so a file the program writes into its own directory, such as ble.sh's runtime state under `run/`, survives an update. An install made before the list was kept has a record and no list, so its first update removes every file the new build lacks apart from the record, then starts the list. A directory with neither, such as one a script installed into, loses nothing: the new build is laid over it.
1. The record is written last, so an install that fails partway is retried by the next `set`.
1. Each update deletes the `.old` files earlier ones left behind once nothing holds them.

## Platform behavior

curl downloads and tar extracts. On Windows both are the copies in System32, by full path: PATH can hold another tar, such as Git's GNU tar, which can't read a zip, and Windows' is bsdtar, which can. Elsewhere both come from PATH.
