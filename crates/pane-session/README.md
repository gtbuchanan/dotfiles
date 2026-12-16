# pane-session

Pairs a tmux or psmux pane with the agent session started in it, so a pane resumes its own conversation. `claude --continue` picks the newest transcript for the working directory and records nothing about which pane wrote it, so two panes open on one repo resume the same conversation. The Claude hooks and the `ccr` shell function call this binary to avoid that. How the hooks, `ccr` and the multiplexer configs fit together is in [docs/claude-code.md](https://github.com/gtbuchanan/dotfiles/blob/main/docs/claude-code.md#pane-session-resume).

## Subcommands

```text
pane-session claude --record|--forget|--resolve [--root DIR]
```

`claude` is the only agent. A bad invocation prints usage and exits 2.

1. `--record` runs from the `SessionStart` hook. It reads the hook payload's `session_id` from stdin and writes the pane's record.
1. `--resolve` runs from `ccr`. It prints the session id recorded for this pane, or nothing.
1. `--forget` runs from the `SessionEnd` hook. It deletes the pane's record.

The pane comes from `TMUX_PANE`, which tmux and psmux both export, so one hook serves every platform.

## Pane records

One JSON file per pane, in `~/.claude/panes/` unless `--root` says otherwise. The file name joins the server and the pane id (such as `%3`), with anything a file name can't hold replaced by `_`. The server comes from the socket's leaf in `$TMUX`, or `default` outside one, so `-L other` gets its own records and a server restart, which changes the pid in the socket's directory, keeps the same ones. A record holds `cwd`, `namespace`, `paneId`, `recorded`, `recordedEpoch` and `sessionId`.

On Windows the `cwd` is written with forward slashes, the spelling the shell script that preceded this binary used, so its records still match.

A record is replaced whole rather than rewritten in place, so a concurrent `--resolve` reads either the old record or the new one.

## Stale records and how they are contained

A server restarts its pane ids from the beginning, so a record outlives its pane and its id can later belong to an unrelated pane. Three rules bound the damage:

1. `--resolve` prints nothing unless the record's `cwd` matches the current directory. A stale pane then falls back to `--continue` instead of resuming a conversation from somewhere else.
1. `--forget` deletes only a record that still names the session that ended, because a pane can start a second session before the first one's `SessionEnd` runs.
1. `--record` first deletes every record older than 30 days. `SessionEnd` is best-effort, and a crash, a SIGKILL or a power loss skips it. A record that can't be parsed or carries no time counts as older than anything.

## Failure behavior of the hooks

Outside a pane (no `TMUX_PANE`), with no home directory, or on any I/O or parse failure, the hooks do nothing and exit 0. A failing `SessionStart` hook shows as an error on a session that is otherwise fine, and a missing record costs only the `--continue` fallback.

## Layout snapshot after record and forget

A successful `--record` or `--forget` starts `~/.local/bin/psmux-layout snapshot --root <records dir>` in the background, if that binary exists. Only Windows installs it, so elsewhere nothing starts. This crate knows nothing about enumerating a server; see psmux-layout for what the snapshot is for.
