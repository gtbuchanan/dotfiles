# dotfiles-dsc-resource

A library implementing the command-line contract that this repo's [DSC v3](https://learn.microsoft.com/powershell/dsc/overview) resources share.

`dsc` runs a command-based resource once per instance and operation:

```text
<binary> get|test|set --input '<instance JSON>'
```

and reads the state it reports back as JSON on stdout. A resource crate implements `Resource` for its instance type, one method per operation, and hands it to the `run!` macro from `main`, which calls `run` with the binary's name and its crate's version as Cargo sets them. `run` parses the arguments and the instance, calls the method, and prints the state it returns. An error goes to stderr behind the binary's name, with exit code 1.

`run` also takes a `manifest` subcommand, which prints the resource manifest `dsc` discovers the resource by. `type`, `description` and whether `set` handles `_exist` and implements pretest come from `Resource`'s consts, and `version` from the resource crate's version. `schemars` generates the embedded schema from the instance type: doc comments supply the properties' descriptions and serde's attributes their names and defaults. An instance declares `_exist` as a field of type `Exist`. `test` returns a `Tested`, the state beside whether it is the desired one, which `run` prints with `_inDesiredState` after the state's properties, which the generated schema declares for every resource. Both properties' schemas refer to DSC's own and bundle them under `$defs`, since dsc can't resolve its canonical schemas yet ([PowerShell/DSC#1033](https://github.com/PowerShell/DSC/issues/1033)).

A binary can bundle several types: given more than one resource, `run!` calls `run_bundle`, which runs each type under a subcommand named for it, the part of its type name after the `/` in kebab case, so `Dotfiles/SymlinkList` would run as `<binary> symlink-list get --input …`. Its `manifest` prints every type's manifest under `resources`, the shape of the `.dsc.manifests.json` file dsc 3.2 and later discover several resources by.

## Manifest snapshot tests

The `testing` feature, for a resource crate's dev-dependencies, adds `assert_manifest!`. Given the binary's path as Cargo sets it, `assert_manifest!(env!("CARGO_BIN_EXE_dsc-download"))` runs its `manifest` subcommand, fails if the binary exits unsuccessfully, and snapshots the JSON with insta, redacting `version` so a release doesn't rewrite the snapshot. It is a macro so that insta names the snapshot after the calling test.
