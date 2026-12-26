# dotfiles-find-program

A library that finds a program on PATH, and on Windows, on the PATH the registry holds too, for the repo's binaries that run another program, such as the [`Dotfiles/VSCodeExtension`](../dsc-vscode-extension/README.md) resource running `code`.

## Finding a program a resource runs

`find` resolves a program the way a resource needs it resolved: on the PATH `dsc` handed it, and on Windows, failing that, on the registry's machine and user PATH, expanded. `dsc` hands every resource the PATH it started with, so a program installed by a resource earlier in the same run is on the registry's PATH only. The registry is read only when the PATH misses.
