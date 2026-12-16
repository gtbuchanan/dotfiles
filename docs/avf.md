# Android Terminal VM (AVF)

Android's Terminal app runs a Debian VM on the Android Virtualization
Framework (AVF). Termux uses it for Docker: Termux cannot run a daemon without
root, and the VM can. Termux's docker CLI drives the VM's daemon over
`ssh://avf`, and Termux's `~/code` is mounted in the VM at the same absolute
path, so a bind mount names the same files on both sides. Wired up on
**Termux**.

## File Map

| File                                                                                                                      | Role                                                                                                                                                                                                                                                          |
| ------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [`.config/mise/tasks/install/binaries`](../.config/mise/tasks/install/binaries)                                           | Builds the repo's Rust binaries, among them `avf`, which it installs into `~/.local/bin`, the `docker` wrapper, into `~/.local/bin/wrappers`, and the buildx plugin, into `~/.docker/cli-plugins`; `run_before_zz-install-binaries.sh` runs it on every apply |
| [`crates/avf/`](../crates/avf/)                                                                                           | [`avf`](../crates/avf/README.md): `bootstrap`, `up`, `provision` and `mount`                                                                                                                                                                                  |
| [`crates/docker/`](../crates/docker/)                                                                                     | The [`docker` wrapper](../crates/docker/README.md), which points docker at the VM                                                                                                                                                                             |
| [`crates/docker-buildx/`](../crates/docker-buildx/)                                                                       | The [buildx plugin](../crates/docker-buildx/README.md) docker runs                                                                                                                                                                                            |
| [`home/.chezmoiexternal.yaml.tmpl`](../home/.chezmoiexternal.yaml.tmpl)                                                   | Fetches Docker's static buildx, which Termux's `docker-cli` lacks, so builds use BuildKit; Renovate moves its version and checksum together                                                                                                                   |
| [`home/.chezmoiignore`](../home/.chezmoiignore)                                                                           | Deploys everything below on Termux only                                                                                                                                                                                                                       |
| [`home/.chezmoiscripts/android/run_onchange_before.sh.tmpl`](../home/.chezmoiscripts/android/run_onchange_before.sh.tmpl) | Installs Termux's `docker-cli` and `docker-compose`, clients only                                                                                                                                                                                             |
| [`home/dot_local/lib/avf-provision.sh`](../home/dot_local/lib/avf-provision.sh)                                           | Runs in the VM: Docker, sshfs, FUSE `user_allow_other`, the docker group                                                                                                                                                                                      |
| [`home/private_dot_ssh/config.tmpl`](../home/private_dot_ssh/config.tmpl)                                                 | The `avf` host: the forwarded port, its own host key alias, a shared connection                                                                                                                                                                               |
| [`test/avf_provision_test.sh`](../test/avf_provision_test.sh)                                                             | shUnit2 suite for the provisioning script, every CI leg (`mise run test:shunit2`)                                                                                                                                                                             |

## Setting Up the VM From Scratch

1. Search Settings for **Linux development environment**, turn on
   **(Experimental) Run Linux terminal on Android**, then open the Terminal
   app and let it download Debian.
1. Run `avf bootstrap` in Termux and paste what it copies into the Terminal
   app's shell.
1. Allow forwarding port 2222 when the app asks, then check with
   `ssh avf true`.
1. Run `avf provision`.
1. Run `docker run --rm hello-world`.

The [`avf` README](../crates/avf/README.md) says what bootstrap installs and why
it is the one step typed inside the VM.

## Bind Mounts Outside ~/code

Only `~/code` is mounted, and the daemon resolves a bind mount from anywhere
else to an empty directory in the VM; see the
[`docker` README](../crates/docker/README.md#bind-mounts-outside-code). The
[`avf` README](../crates/avf/README.md) covers who owns files written through
the mount.

## Port Forward Prompts

The Terminal app asks to forward each port a process in the VM listens on.
A container port published with `-p` raises one, for `docker-proxy`; allow it
to reach the container from Android as `localhost:<port>`. The prompt passes
quickly, and the app's settings keep a toggle per port under Listening ports.
Leaving "auto-forward all ports" off keeps every port opt-in.

containerd's CRI plugin, which Docker never uses, listened on a random port
each start and raised a prompt every boot, so provisioning turns it off.

## VM Lifecycle

The VM runs while the Terminal app's process does, and has stayed up for half
an hour with the app in the background and the screen off. Android can still
kill it; the next `docker` or `avf` command starts it again. Containers come
back with it only if they have a restart policy.

The shared connection lasts ten minutes past its last session and keeps the
groups it logged in with. Rerunning `avf provision` repairs a VM whose setup
drifted; the [`avf` README](../crates/avf/README.md) says how it stops the
shared connection and why rerunning is safe.

## Recovering After a VM Reset

Turning **(Experimental) Run Linux terminal on Android** off clears the VM's
data, which resets it as well.

A reset VM generates a new host key, which ssh refuses as a mismatch. Clear the
old one with `ssh-keygen -R avf`, then run `avf bootstrap` and
`avf provision` again.

## Diagnosing the VM

| Symptom                              | Cause and fix                                                                                        |
| ------------------------------------ | ---------------------------------------------------------------------------------------------------- |
| `avf up` times out                   | Look in the Terminal app, which stays in front                                                       |
| `avf up` cannot launch the activity  | An app update renamed it; see the [`avf` README](../crates/avf/README.md)                            |
| `avf mount` reports sshfs stopped    | Read `~/.local/state/avf/mounts/code/log`                                                            |
| `docker` reports permission denied   | A session that predates the docker group. `ssh -O stop avf` sends the next one through a fresh login |
| `ssh avf` reports a changed host key | The VM was reset; see [Recovering After a VM Reset](#recovering-after-a-vm-reset)                    |
