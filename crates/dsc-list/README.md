# dotfiles-dsc-list

A library for the repo's DSC resources whose instance keeps a list of items installed, or absent, by its `_exist`: [`Dotfiles/VSCodeExtension`](../dsc-vscode-extension/README.md), [`Dotfiles/WinGetPackage`](../dsc-winget-package/README.md) and [`Dotfiles.Windows/VSComponents`](../dsc-vs-components/README.md). Each resource reads what its system holds and decides how to settle the difference; `unsettled` works out the difference.

## Unsettled list rules

`unsettled` returns the items still missing from a list kept installed, or still present in a list kept absent, and `try_unsettled` does the same for a check that can fail. Both follow these rules:

1. An item is named once, whatever the case of its key: package managers match IDs without regard to case, so a list naming one twice settles it once. The system is asked about each key once.
1. The items keep the list's order, so what the resource installs or reports follows the instance.
1. A list kept absent reports `_exist: true` while any of its items is still installed, and `false` once none is.
