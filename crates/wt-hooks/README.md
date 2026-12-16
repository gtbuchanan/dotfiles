# wt-hooks

The `pre-start` and `post-start` hooks [worktrunk](https://worktrunk.dev) runs when it creates a worktree. The user-level worktrunk config (`home/.chezmoitemplates/worktrunk-config.toml`) wires both to this binary. For how the config and the `wt` shim fit together, see [docs/worktrunk.md](https://github.com/gtbuchanan/dotfiles/blob/main/docs/worktrunk.md).

## Subcommands

```text
wt-hooks pre-start <worktree> <primary>
wt-hooks post-start <worktree> [--pr <number>]
```

worktrunk passes `worktree_path` and `primary_worktree_path`, and `pr_number` only for `wt switch pr:<n>`.

## pre-start file mirroring

A blocking hook, so the worktree is usable the moment creation returns. It copies these untracked files from the primary worktree to the same relative path:

1. Ignored files named `*.local`, `*.local.*` or `*.user`, in any case (.NET writes `appsettings.Local.json`). A directory never matches, nor does a name that only starts with `local`.
1. Visual Studio state under `.vs/<solution>/`: `config/applicationhost.config` (the IIS Express bindings that `.local` files reference) and each `v*` directory's `.suo`. The caches beside them are left for Visual Studio to regenerate.

A file that fails to copy is reported on stderr and skipped, since worktrunk reports a failing hook as a failed worktree creation. Trust in the worktree's mise config is left to mise, which extends the main checkout's trust to its worktrees.

## post-start project setup

A background hook, so slow setup doesn't block creation. It runs after `pre-start` has mirrored the per-checkout files. It picks the first that applies:

1. The mise task `prepare`, then `bootstrap` (which predates mise's built-in `bootstrap` command and stays until projects have moved to `prepare`), through `mise run`.
1. `pnpm install --frozen-lockfile`, when `pnpm-lock.yaml` exists.
1. `npm ci`, when `package-lock.json` exists.
1. Nothing.

Without mise installed, only the two package-manager fallbacks apply.

### post-start skips setup in untrusted checkouts

Every step runs code from the checkout, so the hook runs nothing, and says so on stderr, in two cases:

- The worktree's mise config is untrusted. `mise tasks ls` fails only for an unreadable config, so it settles trust before any task lookup, where `mise tasks info` would fail for a missing task too. A worktree lands here when its config needs trust and nothing has trusted the main checkout, as in a fresh clone whose first act is `wt switch --create`. Read the config, run `mise trust` in the main checkout, and run the setup by hand. The package-manager fallback is skipped too, because its install scripts come from the same checkout.
- `--pr` names a pull request from a fork. mise extends the main checkout's trust to the worktree by path, and install scripts never consult trust, so a fork's code would otherwise run unreviewed. The hook asks `gh pr view` whether the request crosses repositories, and a failed lookup counts as a fork. A pull request from another branch of the same repository gets its setup, since push access is the boundary trusted here.

### post-start exit codes

A skip exits 0, because worktrunk reports a failing post-start hook as a failed worktree creation and the worktree is fine. Otherwise the hook exits with the setup's own status, 127 when its program isn't on PATH, and 126 when the program can't start. Programs resolve through PATH by `PATHEXT` (the `which` crate) because on Windows `Command` searches System32 first and pnpm and npm are `.cmd` shims.
