# docker

Termux's `docker` wrapper. It runs Termux's docker CLI against the Docker daemon in the Terminal app's VM, since Termux cannot run a daemon without root. See [docs/avf.md](https://github.com/gtbuchanan/dotfiles/blob/main/docs/avf.md) for the VM itself.

## Daemon routing

Unless the caller picked a daemon, the wrapper:

1. Runs `avf mount`, which starts the VM and mounts `~/code` at the same path, so a bind mount from under `~/code` names the same files on both sides. A failing `avf mount` ends the wrapper with its exit code.
1. Sets `DOCKER_HOST=ssh://avf`, which docker reaches over the `avf` host's shared ssh connection.
1. Replaces itself with `$PREFIX/bin/docker` and the original arguments.

A non-empty `DOCKER_HOST` or `DOCKER_CONTEXT` picks another daemon, and the wrapper runs docker untouched without starting the VM. A context counts because `DOCKER_HOST` would override it and docker only warns about that.

## Bind mounts outside ~/code

Only `~/code` is mounted in the VM. The daemon resolves a bind mount from anywhere else, `$TMPDIR` included, to an empty directory in the VM.

## Platform and tests

Termux only; elsewhere the binary reports that and exits 1. The Termux prefix comes from `TERMUX__PREFIX`, then `PREFIX`, through `dotfiles-termux`. `tests/wrapper.rs` runs the built binary against stubs in a sandbox.
