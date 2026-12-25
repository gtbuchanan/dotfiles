# dotfiles-dsc-resource

A library implementing the command-line contract that this repo's [DSC v3](https://learn.microsoft.com/powershell/dsc/overview) resources share.

`dsc` runs a command-based resource once per instance and operation:

```text
<binary> get|test|set --input '<instance JSON>'
```

and reads the state it reports back as JSON on stdout. A resource crate implements `Resource` for its instance type, one method per operation, and hands it to `run` from `main` with the binary's name. `run` parses the arguments and the instance, calls the method, and prints the state it returns. An error goes to stderr behind the binary's name, with exit code 1.

## Finding a program a resource runs

`find` resolves a program the way a resource needs it resolved: on the PATH `dsc` handed it, and on Windows, failing that, on the registry's machine and user PATH, expanded. `dsc` hands every resource the PATH it started with, so a program installed by a resource earlier in the same run is on the registry's PATH only. The registry is read only when the PATH misses.
