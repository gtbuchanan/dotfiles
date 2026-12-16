# avf

Drives the Debian VM of Android's Terminal app, which runs on the Android Virtualization Framework, from Termux. Termux cannot run a Docker daemon without root and the VM can, so `avf` starts the VM, provisions it, and mounts Termux's `~/code` in it at the same absolute path. The `docker` wrapper calls `avf mount` before every command. Setup steps and VM recovery live in [docs/avf.md](https://github.com/gtbuchanan/dotfiles/blob/main/docs/avf.md).

## Subcommands

Run `avf` bare for usage.

- `avf bootstrap` copies a one-line setup command to the clipboard with `termux-clipboard-set`, or prints it when the clipboard is unreachable. Paste it into the Terminal app's shell. It installs sshd on the port the `avf` host in `~/.ssh/config` names, authorizes `~/.ssh/primary.pub`, and turns password logins off, since the forwarded port is open to every app on the phone. Every step is safe to repeat. This is the one step typed inside the VM, because the VM shares nothing with Termux and sshd on a forwarded port is its only way in.
- `avf up` returns at once while the `avf` host's shared ssh connection is open. Otherwise it probes sshd with `ssh-keyscan`, launches the Terminal app through `am start` when nothing answers, waits for sshd, and brings Termux back to the front. On a timeout the Terminal app stays in front, since whatever held the VM up, such as a permission prompt, is most likely showing there.
- `avf provision` runs `up`, then pipes `~/.local/lib/avf-provision.sh` into the VM, which installs Docker and sshfs and repairs whatever of their setup drifted. The script runs in full every time and checks before it changes anything. Afterward `avf` stops the shared connection (`ssh -O stop avf`) so the next session logs in with the docker group; sessions already riding the connection keep running.
- `avf mount` runs `up`, then ensures `~/code` is mounted in the VM. It pipes Termux's `sftp-server` into `ssh avf sshfs -o passive`, so sshfs in the VM speaks SFTP over the session Termux opened and Termux needs no sshd. The session runs detached under `setsid` and carries the mount for as long as it lives. `sftp-server` runs with `-u 000` so Termux's 077 umask does not narrow modes a second time. Writes land owned by the Termux user, root in a container included.

## Environment and state files

- `AVF_UP_TIMEOUT`: seconds `up` waits for sshd, default 120.
- `AVF_MOUNT_TIMEOUT`: seconds `mount` waits for the VM to report the mount, default 30. A session that outlasts it is stopped, so the next run does not start a second one beside it.
- A timeout value that is not a whole number of seconds is ignored with a warning.
- `~/.local/state/avf/mounts/<path>/pid` and `log` record a mount's session and its stderr, `<path>` being the mounted path under home with `/` as `_`. `avf mount` prints the log when sshfs stops early.
- `~/.local/state/avf/mount.lock` serializes mounts, so two docker commands starting together do not tear down each other's mount.

## Behavior worth knowing

- The ssh host and port come from `ssh -G avf`, not from a copy in the crate, so sshd listens wherever ssh connects.
- A live session pid is not proof of a live mount, because Android reuses pids. `mount` also asks the VM over the shared connection. When the VM cannot be asked, it leaves the mount alone and fails rather than remount one that may be serving. A stale mount is lazily unmounted before the new session starts.
- `up` launches the Terminal app by activity name read from the APK's manifest, which is not a public interface. An app update can rename it, and `up` then reports the launch failure instead of waiting.
- Only `~/code` is mounted; the rest of home holds keys and credentials.
- Termux only. The binary builds on other platforms but reports that it runs on Termux alone.
