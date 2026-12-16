# ssh-agent-seed

Loads every SSH private key in the Bitwarden vault into the agent `SSH_AUTH_SOCK` names, so Android keeps no private key on disk. Termux's `start_agent()` override in `~/.ssh/start_agent.sh` runs it after starting a fresh agent and falls back to a plain `ssh-add` when it fails. `ssha` sources that hook and is also Git's `core.sshCommand`, so Git inherits the seeding. `install:binaries` installs the binary. See [`docs/ssh.md`](https://github.com/gtbuchanan/dotfiles/blob/main/docs/ssh.md) for the hook and its surrounding wiring.

## Behavior

The binary takes no arguments. It lists the vault items that carry an SSH key and streams each private key to `ssh-add -` on stdin, so a key never reaches disk or a command line. It exits 0 when at least one key loaded and 1 otherwise, so the caller can fall back. It reports every key's failure on stderr even when another key loads, since the cause of one failure, such as a missing `ssh-add` or an unreachable agent, is what a summary would hide.

- **The session stays out of the shell.** It comes from the `bw` wrapper's `session key` and reaches `bw` alone, not this process's environment, so it stays out of the agent, `ssh-add` and the shell that sourced the hook.
- **Sync before listing.** The CLI serves a local copy of the vault and refreshes it only on an explicit sync, so a key added from another device would otherwise stay invisible. The sync is best-effort, and an offline cold start proceeds from the local copy.
- **No key lifetime.** Keys carry no `-t`. Termux's `source-ssh-agent.sh` refills a running but empty agent with a bare `ssh-add`, which finds no keys on disk, so an expired key would leave ssh with none until the agent is killed. The agent's own lifetime bounds exposure. For per-use confirmation, add `-c` to the `ssh-add` call; `SSH_ASKPASS` already routes to a Termux popup, so every signature would prompt.
- **stdout goes to stderr.** `start_agent()` runs in the shell of every ssh wrapper, whose stdout may be a pipe its caller parses, so `ssh-add`'s stdout is redirected to stderr.
- **A final newline is added.** OpenSSH rejects a key whose last line is unterminated, and the vault keeps the key as it was pasted.

## Failure modes

Seeding unlocks the vault, so the first agent start of a session costs a fingerprint prompt and a few seconds of `bw` startup. A locked or unreachable vault, or one holding no SSH key, makes the binary exit 1 and the hook fall back to a plain `ssh-add`, so behavior degrades to stock instead of breaking `ssh`.
