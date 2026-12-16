# ssh-askpass

Termux's `SSH_ASKPASS` helper. OpenSSH passes the prompt as the sole argument and reads the answer from stdout, so nothing else is written there. It raises native dialogs through `termux-dialog` (the Termux:API app and package), which reach the user although ssh owns the helper's stdout and may have redirected its stdin, and which let Android password-manager autofill target a real field. `install:binaries` installs it; `home/dot_profile.tmpl` sets `SSH_ASKPASS` and `SSH_ASKPASS_REQUIRE=force`. Other platforms print an error and exit 1. See [`docs/ssh.md`](https://github.com/gtbuchanan/dotfiles/blob/main/docs/ssh.md#android) for the Android SSH setup.

## Prompt handling by shape

`force` routes every prompt here, so the helper sorts them by shape instead of treating each as a secret. A failure aborts the connection, so the helper always answers except when the user cancels a dialog.

- **Host-key questions** (`(yes/no…`) get a confirm dialog. Anything but an explicit yes, a dismissed dialog included, answers `no`; a host key is never accepted by default. The confirm dialog renders the question as wrapped body text, so the host and fingerprint stay legible. A text field would let the user return ssh's third answer, the expected fingerprint, but draws its hint as a placeholder, truncated and erased once typing starts, leaving nothing to compare against. Reading the key beats pasting it, so `[fingerprint]` is stripped from the question shown and not offered.
- **Host passwords** (`user@host's password:` and keyboard-interactive `(user@host) Password:`) are looked up in the vault. A hit answers with no dialog. A miss, an ambiguous match or an unavailable vault prints the reason to stderr and falls through to a masked field.
- **Everything else**, such as key passphrases, has no host to key on and goes straight to the masked field.

## Vault lookup for host passwords

Mark a host by adding an `ssh://<host>` URI to its vault item. The helper tries the host named in the prompt, the `HostName` that `ssh -G` resolves it to, and the short name, in that order, because the prompt may name the host by alias while the item stores the full name, or the reverse. `ssh -G` only parses the config and does not connect.

URIs match exactly in the helper, never through `bw`'s own URI matching, which defaults to the base domain and would hand one host's password to another. A single `bw` search by the short name covers every spelling, since each `bw` call spends seconds starting Node. The search syncs first, so a password rotated elsewhere is never served stale. Two matching items are refused rather than guessed between.

`ssh -G` runs `$PREFIX/bin/ssh` by path. The `ssh` wrapper on PATH can start and seed an agent, raising a fingerprint prompt, just to parse a config.

A host without a vault, or without the `bw` wrapper, counts as a miss and gets the dialog. The prompt is read lossily, so a prompt naming a non-UTF-8 key path cannot panic and abort the connection.
