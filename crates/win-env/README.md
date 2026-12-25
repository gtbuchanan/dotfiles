# dotfiles-win-env

A library for reading and writing a user or machine environment variable in the Windows registry, as `HKCU\Environment` and `HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment` hold it. [`Dotfiles.Windows/PathEntry`](../dsc-path-entry/README.md) manages `PATH` entries through it.

## Variable rules

1. A variable is a list of `;`-separated entries; `split` drops empty ones, and `read` returns an empty list for a variable that doesn't exist.
1. `read` returns entries as stored, `%NAME%` unexpanded, and `expand` expands one the way Windows does, through `ExpandEnvironmentStringsW`.
1. `write` keeps an existing `REG_SZ` value plain unless an entry names a variable, which only `REG_EXPAND_SZ` expands. A new value is `REG_EXPAND_SZ`.
1. Off Windows, `read` and `write` fail, and `expand` returns an entry unchanged.
