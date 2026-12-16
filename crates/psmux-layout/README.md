# psmux-layout

Saves every session, window and pane on a psmux server to `~/.psmux/layout.json`, once or on an interval, and rebuilds them after a reboot, resuming each pane's own Claude conversation. psmux is the Windows multiplexer; the binary is installed on Windows only, though it falls back to `pmux` and then `tmux` when `psmux` isn't on PATH (psmux ships a `tmux` shim, so `tmux` comes last). How the multiplexer config, `pane-session` and the PowerShell profile fit together is in [docs/tmux.md](https://github.com/gtbuchanan/dotfiles/blob/main/docs/tmux.md#layout-snapshot-and-restore).

## Subcommands

`psmux-layout --help` lists every option.

1. `snapshot` saves the layout once. It names the server from `--namespace`, else from `$TMUX`, and writes nothing when neither identifies one.
1. `autosave` runs `snapshot` every `--interval` seconds (15 minutes by default) until `psmux ls` stops answering. It sleeps first, because the boot that starts it has just taken a snapshot, or will when the first Claude session starts. It addresses `--namespace` (default `default`) and never reads `$TMUX`, which in a loop names whatever started it, if anything.
1. `restore` rebuilds the layout saved at `--layout`, giving up on a pane that hasn't settled within `--idle-timeout` seconds (two minutes by default).

`--layout` (default `~/.psmux/layout.json`) is accepted by all three, and `--root` (default `~/.claude/panes`, the pane-session records) by `snapshot` and `autosave`.

Every failure past argument parsing exits 0 silently. All three run in the background with no one to report to, and a snapshot that writes nothing costs a restore some freshness rather than correctness.

## Why autosave runs on a clock

A Claude session's start and end miss everything between them: a pane opened, closed, or moved to another directory. psmux has no hook that catches it. `pane-exited` fires when a shell exits, but `kill-pane` and `kill-window`, which prefix-`x` and prefix-`&` are bound to, fire nothing at all. A clock is the only thing that sees every change.

## Where the files go

The `layout.json` is replaced whole, so a restore reading mid-write never sees half a file. Beside it:

1. `layouts/` is the history: every layout written, named by the millisecond and pid that took it (`layout-<date>-<time>.<ms>-<pid>.json`). It is what a restore that rebuilt nothing can be reconstructed from by hand. Within minutes of a boot the boot's own snapshot replaces `layout.json`, and the pane records can't stand in, because a new server reissues pane ids and sessions started after the reboot overwrite the records of the panes open before it.
1. `layout.json.lock`, `layout.json.pending` and `layout.json.autosave` carry the locking below. They are never deleted, since deleting a lock file lets a later caller lock a new file while an earlier one still holds the old.

Each layout records the server's pid, which identifies the boot a save belongs to. Only `$TMUX` carries the pid, so a snapshot taken through `--namespace` records none.

### History pruning

A save whose session tree matches the newest history entry adds nothing, since an idle machine would otherwise write ninety-odd identical copies a day. The comparison ignores `saved` and `serverPid`, which differ on every save. Entries older than 30 days are swept, the window `pane-session` keeps its own records for, except that the five newest always survive: a machine left alone past the window would otherwise lose its whole history on the next boot, the one moment it is wanted. Both rules come from tmux-resurrect. Only names the history gave are ever swept.

## Concurrent snapshots

One snapshot runs at a time per layout, under an OS file lock that ends with the process holding it, so a crash leaves nothing behind to block the next one. A snapshot that finds the lock held files a request in `.pending` and exits, and the holder takes one more snapshot before letting go. A burst of Claude session starts and ends therefore costs at most two snapshots back to back. A second `autosave` finds `.autosave` held and stands down without disturbing the first.

## How restore rebuilds a layout

`restore` runs once per server lifetime, from a `run-shell` line at the top level of `dot_tmux.conf.tmpl`, which psmux reads once per server rather than on each attach. It reads the layout once, up front, because Claude sessions on the new server rewrite the same file while the restore runs.

1. Every index used is the one psmux prints for what it just created (`-P -F`), never a saved index. Closing a tab doesn't reflow the ones after it, so saved indices carry gaps, and a new server may number everything differently.
1. A session of the same name already on the server is handled by what it holds. psmux creates the boot session before the restore starts, so a session whose single pane runs only `default-shell` is that placeholder and is adopted: its window is renamed, the saved panes are split into it, and its pane is sent a `cd` to the saved directory first, because `claude --resume` finds a conversation only from the directory that recorded it. A session with more than one pane belongs to someone and is left alone, as is one whose lone pane never sits idle at the shell. The restore can arrive while the profile still runs, or after the user has started Claude in that pane, so a lone pane is polled every half second until it first sits idle, and left alone once the timeout passes.
1. The saved layout string is applied with `select-layout`, only to a window of more than one pane, since a lone pane fills its window and each psmux call costs 400-800ms.
1. The window that was active is selected last, because `new-window` switches to what it creates and an earlier selection would be undone.
1. A pane that recorded a session id gets `claude --resume <id>` typed in, never `ccr` or `--continue`. A new server numbers panes from the start, so the live pane-id lookup `ccr` does can't match, and `--continue` picks the wrong conversation once two restored panes share a directory.

### Restore timing

Keys sent to a pane before its shell is reading are lost. Of five panes typed into as they started together, none ran the line. The shell is the pane's foreground process from the moment it starts, so that alone proves nothing. A pane is ready once it is idle at the shell with the cursor past column 0, which means the prompt has been drawn. Each pane gets a single line, the adopted pane's `cd` and `claude --resume` joined with `;`, because a second line sent during startup was lost where the first ran. A pane that hasn't drawn its prompt within the timeout is skipped.

Restore creates every session, window and pane before waiting on any, and watches all pending panes with one `list-panes -a` per poll. Against a real boot of a three-pane layout that took the last line typed from 12.7s to 8.2s.

## Addressing the server

The unnamed default server is reached with a bare `psmux` call. `-L default` addresses a different, unrelated socket: measured live, it reported "no server running" for a server a bare `psmux ls` had just listed. Only a named server gets `-L <name>`.

## Testing

The unit tests drive save, restore and the autosave loop through the `Server` trait and, for restore, a `Clock` trait, so they wait on nothing. The integration tests in `tests/` run the built binary against a `psmux` shell stub on PATH, so the autosave and restore ones run on Unix only.
