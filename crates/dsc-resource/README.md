# dotfiles-dsc-resource

A library implementing the command-line contract that this repo's [DSC v3](https://learn.microsoft.com/powershell/dsc/overview) resources share.

`dsc` runs a command-based resource once per instance and operation:

```text
<binary> get|test|set --input '<instance JSON>'
```

and reads the state it reports back as JSON on stdout. A resource crate implements `Resource` for its instance type, one method per operation, and hands it to `run` from `main` with the binary's name. `run` parses the arguments and the instance, calls the method, and prints the state it returns. An error goes to stderr behind the binary's name, with exit code 1.
