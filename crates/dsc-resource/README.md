# dotfiles-dsc-resource

A library implementing the command-line contract that this repo's [DSC v3](https://learn.microsoft.com/powershell/dsc/overview) resources share.

`dsc` runs a command-based resource once per instance and operation:

```text
<binary> get|test|set --input '<instance JSON>'
```

and reads the state it reports back as JSON on stdout. A resource crate implements `Resource` for its instance type, one method per operation, and hands it to `run` from `main` with the binary's name. `run` parses the arguments and the instance, calls the method, and prints the state it returns. An error goes to stderr behind the binary's name, with exit code 1.

A resource that also implements `Manifest` hands itself to `run_with_manifest` instead, which adds a `manifest` subcommand printing the resource manifest `dsc` discovers it by. `type`, `description` and whether `set` handles `_exist` and implements pretest come from `Manifest`'s consts, and `version` from the resource crate's `CARGO_PKG_VERSION`, which `main` passes. `schemars` generates the embedded schema from the instance type: doc comments supply the properties' descriptions and serde's attributes their names and defaults. An instance declares `_exist` and `_inDesiredState` as fields of type `Exist` and `Option<InDesiredState>`, whose schemas refer to DSC's own and bundle them under `$defs`, since dsc can't resolve its canonical schemas yet ([PowerShell/DSC#1033](https://github.com/PowerShell/DSC/issues/1033)).
