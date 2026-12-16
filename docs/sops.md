# SOPS Age Identity

The age identity that decrypts SOPS-encrypted secrets lives in the Bitwarden vault rather than in `~/.config/sops/age/keys.txt`. sops reads it through `SOPS_AGE_KEY_CMD`, which names a helper that fetches it on each run, so the key exists in memory for one sops invocation and never on disk. Wired up on **Termux, personal hosts**.

## SOPS File Map

| File                                                                            | Role                                                                   |
| ------------------------------------------------------------------------------- | ---------------------------------------------------------------------- |
| [`.config/mise/tasks/install/binaries`](../.config/mise/tasks/install/binaries) | Installs the helper on personal Termux hosts only                      |
| [`crates/command-guard/`](../crates/command-guard/README.md)                    | Refuses an agent running the helper with any subcommand but `check`    |
| [`crates/sops-age-key/`](../crates/sops-age-key/README.md)                      | The helper: session from `bw session key`, key from `bw`               |
| [`crates/vault/`](../crates/vault/README.md)                                    | Vault access: one session, `bw` scoped to it, sync before every search |
| [`home/dot_profile.tmpl`](../home/dot_profile.tmpl)                             | Exports `SOPS_AGE_KEY_CMD`, under the same gate                        |

## Diagnosing a Failed SOPS Decrypt

Run `sops-age-key check`, never the bare command, which prints the key. The [`sops-age-key` README](../crates/sops-age-key/README.md#usage) says why sops hides the reason.
