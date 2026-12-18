# ssh-askpass

The `SSH_ASKPASS` helper on Termux and personal Windows hosts. OpenSSH passes the prompt as the sole argument and reads the answer from stdout, so nothing else is written there. It answers through native dialogs, which reach the user although ssh owns the helper's stdout and may have redirected its stdin. `install:binaries` installs it; on Termux `home/dot_profile.tmpl` sets `SSH_ASKPASS` and `SSH_ASKPASS_REQUIRE=force`, and on Windows the PowerShell profile does. Other platforms print an error and exit 1. See [`docs/ssh.md`](https://github.com/gtbuchanan/dotfiles/blob/main/docs/ssh.md) for each platform's SSH setup.

| Platform | Secret                                                    | Host-key question                     |
| -------- | --------------------------------------------------------- | ------------------------------------- |
| Termux   | `termux-dialog`'s masked field, which autofill can target | `termux-dialog`'s confirm dialog      |
| Windows  | The Windows Security credential prompt                    | A task dialog, with No as its default |

The Windows credential prompt shows what the secret is for as fixed text above its one field: `user@host` for a password, the key's file name for a passphrase. A task dialog needs Common Controls v6, so `build.rs` embeds a manifest asking for it, with per-monitor DPI awareness.

## Prompt handling by shape

`force` routes every prompt here, so the helper sorts them by shape instead of treating each as a secret. A failure aborts the connection, so the helper always answers except when the user cancels a dialog.

- **Host-key questions** (`(yes/no…`) get a confirm dialog. Anything but an explicit yes, a dismissed dialog included, answers `no`; a host key is never accepted by default. The confirm dialog renders the question as wrapped body text, so the host and fingerprint stay legible. A text field would let the user return ssh's third answer, the expected fingerprint, but draws its hint as a placeholder, truncated and erased once typing starts, leaving nothing to compare against. Reading the key beats pasting it, so `[fingerprint]` is stripped from the question shown and not offered.
- **Host passwords** (`user@host's password:` and keyboard-interactive `(user@host) Password:`) are looked up in the vault. A hit answers with no dialog. A miss, an ambiguous match or an unavailable vault prints the reason to stderr and falls through to a masked field.
- **Everything else**, such as key passphrases, has no host to key on and goes straight to the masked field.

## Vault lookup for host passwords

Mark a host by adding an `ssh://<host>` URI to its vault item. The helper tries the host named in the prompt, the `HostName` that `ssh -G` resolves it to, and the short name, in that order, because the prompt may name the host by alias while the item stores the full name, or the reverse. `ssh -G` only parses the config and does not connect.

URIs match exactly in the helper, never through `bw`'s own URI matching, which defaults to the base domain and would hand one host's password to another. A single `bw` search by the short name covers every spelling, since each `bw` call spends seconds starting Node. The search syncs first, so a password rotated elsewhere is never served stale. Two matching items are refused rather than guessed between.

On Termux `ssh -G` runs `$PREFIX/bin/ssh` by path. The `ssh` wrapper on PATH can start and seed an agent, raising a fingerprint prompt, just to parse a config. Windows has no such wrapper and runs `ssh` from PATH.

A host without a vault, or without the `bw` wrapper, counts as a miss and gets the dialog. The prompt is read lossily, so a prompt naming a non-UTF-8 key path cannot panic and abort the connection.
