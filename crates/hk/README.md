# hk

Termux launcher for [hk](https://hk.jdx.dev). mise cannot install hk on Termux, so a chezmoi external fetches the static musl release to `~/.local/share/hk/hk` and this launcher runs it. On non-Unix targets it exits 1.

## CA bundle

hk evaluates `hk.pkl` with its embedded pklr, which finds no CA roots on Android, so the launcher sets `SSL_CERT_FILE` to Termux's bundle unless the caller set one. hk runs in the foreground so it keeps its terminal for progress.

## Package fetch recovery

pklr fetches each `package://` import the first time a config needs it, and the musl build cannot resolve names through Android. When hk exits non-zero, the launcher runs `hk validate` in the same tree (the last `--cd` before any `--`, else the working directory). If the output says pklr failed an HTTP fetch for a package, the launcher:

1. Follows the URL's redirects with Termux's curl, which resolves through bionic, to collect each host.
1. Validates once more under proot, with those hosts in a hosts file.
1. Repeats while `hk validate` names another missing package, for a bounded number of rounds.
1. Reruns the original command against the warm cache.

pklr names one missing package per evaluation, and a package's own dependency appears only once its parent is cached, hence the rounds. Each validation has a time limit and is killed on expiry, so a stalled fetch fails rather than hanging a commit or an apply. A config that fails to load runs no steps, so the rerun repeats nothing. If the failure is not a package fetch, or a fetch fails, the launcher exits with hk's original status.

proot slows every process it runs, so only these validations run under it, never hk's steps.

## Why the pinned binary

Termux's own `hk` package resolves names and finds the CA bundle unaided, but it follows Termux's release cadence. hk must match the version a repo's `hk.pkl` amends; a newer hk rejects an older config with `Expected value of type Config#Step, but got type Config#Step`. Cache seeding at apply time and the rest of the Termux lint toolchain are in [`docs/mise.md`](https://github.com/gtbuchanan/dotfiles/blob/main/docs/mise.md).

## Exit status

A missing hk binary exits 127. Otherwise the status is hk's, from the first run or, after recovery, from the rerun.
