# dotfiles-test-utils

Fixtures for testing a built wrapper in a temporary directory against stub commands. Meant as a dev-dependency.

`Sandbox` is a temporary directory, removed on drop, whose root every command it runs sees as `SANDBOX`. It offers `output`, `output_with_stdin`, `path_with`, `read` and `exists`.

## Native and shell stubs

- `answering_stub` and `failing_stub` copy in the `test-stub` binary and run on every OS, Windows included. The stub records its arguments, one per line, to a `.args` file beside it, read back with `recorded_args`. That file holds the last run alone, so each run also adds a line to a `.runs` file, which `runs` counts for a test asserting how often the stub ran, or that it didn't. `record_env` names an environment variable for it to record on each run, read back with `recorded_env`, for a test asserting what a wrapper put in the stub's environment. A `.answer` file holds what it prints and a `.exit` file the code it exits with.
- `stub` and `recording_stub` take an sh body and run on Unix only. Extend `test-stub` rather than reach for them when a test should cover Windows.

The library builds `test-stub` through Cargo with escargot on first use, because Cargo builds no binary of a dependency for a dependent's tests.

## Lock around stub writes and spawns

A child forked while another thread holds a stub open for writing keeps that descriptor until it execs, and exec of a file open for writing fails with ETXTBSY. Writing a stub and spawning a child therefore take one lock. Code under test that starts processes itself runs inside `Sandbox::spawning` for the same reason.
