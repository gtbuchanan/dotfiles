# dsc-path-entry

The `Dotfiles.Windows/PathEntry` [DSC v3](https://learn.microsoft.com/powershell/dsc/overview) resource. It owns one entry of a user or machine PATH-like variable, where DSC ships no resource that fits. The entry must be present and must precede each entry `before` names that is present too. Each concern can then own its own entry without contending with the others for a position. `Microsoft.Windows/EnvironmentPathVariable` places entries first or last instead, and two instances on one variable move each other on every run. How documents, runners and repo-built resources fit together is in [docs/dsc.md](https://github.com/gtbuchanan/dotfiles/blob/main/docs/dsc.md#repo-resources).

## Manifest and binary

`dsc-path-entry manifest` prints the resource manifest, which names the binary as its executable. `install:binaries` writes it beside the binary, and dsc-apply puts that directory on the PATH it hands `dsc`, which is how `dsc` discovers the manifest and resolves the bare `dsc-path-entry` executable name in it.

The manifest declares the type name and version, the instance schema, and how `dsc` calls the binary for each operation:

```text
dsc-path-entry get|test|set --input '<instance JSON>'
```

The binary prints the resulting state as JSON on stdout. An error goes to stderr behind `dsc-path-entry:` with exit code 1. The manifest's embedded schema is generated from the `Instance` struct in `src/instance.rs`, so the struct's doc comments are the properties' descriptions. `tests/snapshots/` holds what the binary prints. The struct rejects unknown properties. `set` declares `handlesExist` and `implementsPretest`: the binary tests for itself and writes only when the state differs, and `_exist: false` removes the entry.

## Instance properties

1. `entry` (required) is the entry, written to the variable as given.
1. `before` lists the entries this one must precede, each when both are present. An entry that has to stay ahead of entries several concerns own names them all here, since none of those concerns can place itself behind it.
1. `scope` is `currentUser` (the default, `HKCU\Environment`) or `allUsers` (`HKLM`'s Session Manager `Environment` key).
1. `variable` defaults to `Path`.
1. `_exist` defaults to true.

`get` and `test` also report `inOrder`, whether the entry precedes every anchor that is present, so a `set` that only moves the entry still shows as a change. `test` adds `_inDesiredState`.

## Comparison and write rules

Entries compare after Windows expands their `%NAME%` references (through `ExpandEnvironmentStringsW`), ignoring case and a trailing `\`. Desired state is the entry present exactly once and ahead of every anchor that is present.

`set` leaves every other entry as it is:

1. An entry already ahead of its anchors keeps its place and its stored text, and loses only later duplicates of itself.
1. An entry that is missing or behind any anchor is inserted just before the first anchor present, or last when none is.
1. The write keeps an existing `REG_SZ` unless an entry contains `%`, which only `REG_EXPAND_SZ` expands, and otherwise stores `REG_EXPAND_SZ`.
1. A variable that doesn't exist reads as empty.

## Platform behavior

The registry access exists on Windows only. Elsewhere the crate builds, and every operation fails with an error saying it manages Windows variables only.
