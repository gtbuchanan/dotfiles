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
| [`crates/avf/`](../crates/avf/)                                                                                           | `avf bootstrap`, `up`, `provision` and `mount`; run it bare for usage. Its tests run under `mise run test:turbo`                                                                                                                                              |
| [`crates/docker/`](../crates/docker/)                                                                                     | The `docker` wrapper: points docker at `ssh://avf` and runs `avf mount` first; its tests run under `mise run test:turbo`                                                                                                                                      |
| [`crates/docker-buildx/`](../crates/docker-buildx/)                                                                       | The buildx plugin docker runs: names Termux's CA bundle, which stock-Go buildx cannot find, then runs the fetched binary                                                                                                                                      |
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
   app's shell. It installs sshd on port 2222, authorizes the primary key and
   turns password logins off.
1. Allow forwarding port 2222 when the app asks, then check with
   `ssh avf true`.
1. Run `avf provision`.
1. Run `docker run --rm hello-world`.

Bootstrap is the one step typed inside the VM. The VM shares nothing with
Termux, and sshd on a forwarded port is its only way in.

## How a Docker Command Reaches the VM

The `docker` wrapper runs `avf mount`, which runs `avf up`:

1. `avf up` returns at once while the `avf` host's shared connection is open.
   Otherwise it probes sshd with `ssh-keyscan`, launches the Terminal app if
   nothing answers, waits for sshd and brings Termux back to the front.
1. `avf mount` returns at once while its ssh session is alive and the VM
   reports the mount. Otherwise it pipes Termux's `sftp-server` into
   `ssh avf sshfs -o passive`, so sshfs in the VM speaks SFTP over the session
   Termux opened and needs no way back in. The session runs detached and
   carries the mount for as long as it lives.
1. The wrapper sets `DOCKER_HOST=ssh://avf` and runs Termux's docker, which
   opens an ssh session per command over the shared connection.

A `DOCKER_HOST` or `DOCKER_CONTEXT` already set picks another daemon, and the
wrapper then leaves the VM alone.

## Bind Mounts Outside ~/code

Only `~/code` is mounted: the rest of home holds keys and credentials the VM
has no use for. The daemon resolves a bind mount from anywhere else, `$TMPDIR`
included, to an empty directory in the VM.

Files written through the mount, by root in a container included, belong to
the Termux user, since `sftp-server` performs every write as that user. New
files and directories keep the mode the creating process asked for: the server
runs with `-u 000`, so Termux's 077 umask does not narrow it a second time.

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
groups it logged in with. `avf provision` stops it after a run, so the next
session logs in with the docker group.

`avf provision` runs the whole script every time, and each step checks the VM
before it changes anything: apt runs only when a package is missing, and
containerd restarts only when its config changed. Rerunning it repairs a VM
whose setup drifted, such as a `fuse.conf` that lost `user_allow_other`.

## Recovering After a VM Reset

Turning **(Experimental) Run Linux terminal on Android** off clears the VM's
data, which resets it as well.

A reset VM generates a new host key, which ssh refuses as a mismatch. Clear the
old one with `ssh-keygen -R avf`, then run `avf bootstrap` and
`avf provision` again.

## Diagnosing the VM

| Symptom                              | Cause and fix                                                                                        |
| ------------------------------------ | ---------------------------------------------------------------------------------------------------- |
| `avf up` times out                   | The Terminal app stays in front; something there, such as a permission prompt, is holding the VM up  |
| `avf up` cannot launch the activity  | An app update renamed it. The component name comes from the APK's manifest, not a public interface   |
| `avf mount` reports sshfs stopped    | It prints the session's stderr, also kept in `~/.local/state/avf/mounts/code/log`                    |
| `docker` reports permission denied   | A session that predates the docker group. `ssh -O stop avf` sends the next one through a fresh login |
| `ssh avf` reports a changed host key | The VM was reset; see [Recovering After a VM Reset](#recovering-after-a-vm-reset)                    |
