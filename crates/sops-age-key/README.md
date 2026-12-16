# sops-age-key

Prints the SOPS age identity from the Bitwarden vault, for sops to read through `SOPS_AGE_KEY_CMD`. The key exists in memory for one sops run and never in `~/.config/sops/age/keys.txt`. Termux personal hosts wire it up: `install:binaries` installs it, and `home/dot_profile.tmpl` exports `SOPS_AGE_KEY_CMD` under the same gate. See [`docs/sops.md`](https://github.com/gtbuchanan/dotfiles/blob/main/docs/sops.md) for the surrounding setup.

## Usage

| Command                 | Does                                                                      |
| ----------------------- | ------------------------------------------------------------------------- |
| `sops-age-key identity` | Prints each `AGE-SECRET-KEY-1` line; the default with no argument         |
| `sops-age-key check`    | Resolves the same way and reports how many identities it found, never one |

Run `check` for diagnosis. A bare `sops-age-key` is `identity` and prints the key, so never run it by hand. sops captures the command's stderr and reports only an exit status, so the reason for a failed decrypt never reaches the terminal; `check` shows it. Exit status is 1 on any failure, and stdout carries nothing but identities, so every diagnostic goes to stderr.

## Vault item format

A secure note named `SOPS/AGE Key` whose notes hold `keys.txt` verbatim, as `age-keygen` writes it. Only the `AGE-SECRET-KEY-1` lines are printed. The search is by name, so the item stays renameable and no vault identifier is committed; `SOPS_AGE_KEY_ITEM` searches another name.

The search is loose, so the hits narrow to items whose notes carry an identity. Two such items are refused rather than guessed between.

## Session scope and what the fingerprint buys

The helper takes the session from the `bw` wrapper's `session key` and hands it to `bw` in its own process. Exporting `BW_SESSION` into the shell would work as well and give up the point: every child of that shell, agent sessions included, could then read the vault without a prompt.

Each resolve therefore costs a fingerprint, and sops loads identities once for each age master key it tries, so a file with several age recipients can ask more than once. The fingerprint is a tripwire, not a boundary: the hardware key carries no per-use authentication, so code running as this user can derive the key-encryption key and skip the dialog. It makes an agent decrypting through sops visible; keeping agents out of the operator's uid would stop one.

## Retiring keys.txt

sops reads `keys.txt` alongside `SOPS_AGE_KEY_CMD` when both exist, so the file keeps working, and keeps the key on disk, until it is deleted. Confirm `sops-age-key check` resolves before removing it.
