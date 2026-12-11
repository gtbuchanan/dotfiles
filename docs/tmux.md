# tmux

A mostly-consistent cross-platform terminal multiplexer from a single config,
[`home/dot_tmux.conf.tmpl`](../home/dot_tmux.conf.tmpl). The backend differs by
platform:

- **Linux, macOS, Android** use [tmux] directly.
- **Windows** uses [psmux], a tmux-command-compatible multiplexer implemented
  for Windows. It reads `~/.tmux.conf`, so the same source file drives both.

Template conditionals (`{{ if eq .chezmoi.os "windows" }}`) fork the places
where the backends diverge.

## File Map

| File                                                                                                                  | Role                                                                                                                                                                              |
| --------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [`home/.chezmoiexternal.yaml.tmpl`](../home/.chezmoiexternal.yaml.tmpl)                                               | Fetches TPM Redux (non-Windows plugin manager)                                                                                                                                    |
| [`home/.chezmoiignore`](../home/.chezmoiignore)                                                                       | Gates `dot_psmux` off non-Windows                                                                                                                                                 |
| [`home/dot_psmux/plugins/psmux-vim-navigator/plugin.conf`](../home/dot_psmux/plugins/psmux-vim-navigator/plugin.conf) | Windows-only psmux plugin: Vim-aware `C-h/j/k/l` binds                                                                                                                            |
| [`crates/psmux-layout`](../crates/psmux-layout/)                                                                      | `snapshot` captures the whole layout to `~/.psmux/layout.json`, and `autosave` repeats it every fifteen minutes — see [Layout Snapshot and Restore](#layout-snapshot-and-restore) |
| [`home/dot_psmux/psmux-restore`](../home/dot_psmux/psmux-restore)                                                     | Rebuilds it at server boot, resuming each pane's own Claude session                                                                                                               |
| [`home/dot_config/powershell/profile.d/25-psmux.ps1`](../home/dot_config/powershell/profile.d/25-psmux.ps1)           | Deletes the saved layout when the last pane's shell exits by hand                                                                                                                 |
| [`home/dot_tmux.conf.tmpl`](../home/dot_tmux.conf.tmpl)                                                               | The multiplexer config; prefix, splits, per-OS tuning, plugin/nav declarations                                                                                                    |
| [`home/private_dot_vim/private_config/plug.vim.tmpl`](../home/private_dot_vim/private_config/plug.vim.tmpl)           | Declares `christoomey/vim-tmux-navigator` — the Vim side, all platforms                                                                                                           |
| [`home/private_dot_vim/private_plugin/settings.vim.tmpl`](../home/private_dot_vim/private_plugin/settings.vim.tmpl)   | Windows-only Vim shell override so edge-forwarding runs `tmux`                                                                                                                    |

## Prefix and Splits

The prefix is remapped from `C-b` to `C-Space`. Splits open in the current
pane's directory. Prefix `C-l` is preserved to send a readline clear-screen,
since unprefixed `C-l` is otherwise a navigation key (see
[Pane Navigation](#pane-navigation)).

## Windows psmux Tuning

psmux-only options in the Windows branch disable warm panes so each pane gets a
fresh shell ([psmux#120](https://github.com/psmux/psmux/issues/120)) and allow
predictions to preserve the user's `PredictionSource`
([psmux#150](https://github.com/psmux/psmux/issues/150)).

## Layout Snapshot and Restore

Windows only. `psmux-layout snapshot` captures every session, window and pane
on the server to `~/.psmux/layout.json` — name, layout string, cwd, and each
pane's own Claude session id, cross-referenced from the per-pane records
[`pane-session`](../crates/pane-session/) keeps (see
[Pane Session Resume](claude-code.md#pane-session-resume)). `pane-session`
backgrounds a call to it on every Claude session start and end, and
`install:binaries` puts the binary in `~/.local/bin` on Windows alone.

One snapshot runs at a time. A snapshot that finds another running leaves a
request beside the layout and exits, and the running one takes a second
snapshot for it before letting go, so a burst of session starts and ends
costs at most two back to back. The lock is the operating system's, so it
ends with the process holding it, and a crash leaves nothing behind to block
the next snapshot.

`psmux-layout autosave` adds a snapshot every fifteen minutes, because a
Claude session's start and end miss everything that happens between them — a
pane opened, closed, or moved to another directory — and psmux has no hook
that would catch it: `pane-exited` fires when a shell exits, but `kill-pane`
and `kill-window`, which prefix-`x` and prefix-`&` are bound to, fire nothing
at all. A clock is the only thing that sees every change.

That is the mechanism psmux-continuum was removed for, so it is worth being
precise about what continuum actually did. Its `client-attached` hook started
`auto_save.ps1` — an unbounded `while ($true)` pwsh loop — once **per
attach**, deduplicated by nothing and reaped by nothing; its own
`plugin.conf` waves this through as "harmless since saves are idempotent",
which is true of the saves and false of the processes. Periodic saving was
never the hazard. `psmux-layout autosave` starts from the top level of
`dot_tmux.conf.tmpl`, which psmux reads once per server lifetime rather than
once per attach, holds a lock so a second instance stands down without
disturbing the first, and exits when `psmux ls` shows the server has gone.

Every layout written is also copied into `~/.psmux/layouts/`, named for the
millisecond it was taken and the pid that wrote it, and that history is what a
restore which rebuilt nothing can be reconstructed from by hand. Without it
the boot's own snapshot is the only record left within minutes, and the
per-pane records cannot stand in: a new server reissues pane ids from the
start, so sessions opened after the reboot overwrite the records naming the
panes that were open before it. Each layout also carries the server's pid,
taken from `$TMUX`, which is what identifies the boot a given save belongs
to.

A save whose session tree matches the newest entry adds nothing: with a
snapshot every fifteen minutes, an idle machine would otherwise write ninety
copies of the same layout a day. The comparison ignores `saved` and
`serverPid`, which differ on every save and between the periodic saver and a
Claude session, so comparing whole files would find a difference every time.
Entries are swept after thirty days — the window `pane-session` keeps its own
records for — except that the five newest always survive, since a machine
left alone past the window would otherwise have its whole history swept on
the next boot, the one moment it is wanted. Both rules are upstream
tmux-resurrect's, which drops a save matching its `last` and keeps five
backups regardless of age; its `last` pointer is unnecessary here, because
`layout.json` is always the current one.

`psmux-restore` reads that file once, when the server itself boots — a
`run-shell` line at the top level of `dot_tmux.conf.tmpl`, which psmux reads
exactly once per server lifetime, not on a later `psmux attach`. That's
deliberate: psmux-continuum's old `client-attached` hook spawned a new,
unbounded 15-minute save loop on every reattach, with no dedup or teardown of
the previous one — a plausible cause of the instability that got continuum
and resurrect removed (`924fc9b`). Piggybacking the save on an event that
already fires, and restoring from a hook that only ever fires once, avoids
that failure mode by construction rather than patching around it.

The session psmux creates at boot is adopted rather than skipped. psmux names
it from the same `last_session` the layout was saved under, and has it running
before the backgrounded restore issues its first command — measured live at
1.3s ahead — so a restore that refused to touch a session already on the
server refused the only session a single-session layout holds, every boot. A
session whose single pane is still running psmux's `default-shell` and
nothing else is that placeholder: restore renames its window, splits the saved
panes into it, and sends the saved directory as a `cd` first, because that
shell started wherever psmux put it and `claude --resume` finds a conversation
only from the directory that recorded it. A session holding more than one
pane belongs to whoever built it and is left alone. A lone pane running
anything else is polled every half second until it first sits idle at the
shell, and is left alone if it hasn't within two minutes: the restore often
arrives while the profile is still running (`mise` was the foreground
process 1.5s into a live boot), and judging the pane on that first look lost
the session. The restore can also arrive late, after the user has started
Claude in the boot pane, and before the shell check existed that Claude got
`cd` and `claude --resume` typed into its prompt.
The restore also reads the layout once, up front, because Claude sessions on
the new server rewrite the same file while it runs.

Restore recreates each pane with `-P -F`, psmux's flag for printing the
index it just assigned, and uses only that for targeting — never a saved
index field. Closing a tab doesn't reflow the ones after it, so a saved
layout can carry gaps, and a fresh server generation can assign completely
different ones regardless; restore's own targeting never depends on either.
It applies the saved layout string via `select-layout`, which the old
psmux-resurrect computed and never called, so restored panes came back in a
default tiled layout no matter what was saved.

The window that was active when the layout was saved is selected last, once
every window exists, because `new-window` switches to what it creates and an
earlier selection would be undone by the next one. psmux-resurrect selected
it too, but from the saved index, which a new server generation has already
reassigned; restore targets the index psmux reported for the window it just
created, as it does everywhere else.

Each pane that recorded a Claude session id is resumed directly —
`send-keys ... "claude --resume <id>"` — never `ccr`/`--continue`. A restored
pane's own live pane-id lookup (what `ccr` does) can never match anything,
since a new server hands out pane ids from `%0`; falling back to `--continue`
there is wrong the instant two restored panes share a directory, the exact
ambiguity the whole pane-session/snapshot chain exists to avoid.

### psmux Restore Timing

Nothing is typed into a pane until its shell is reading, because keys sent
earlier are lost: of five panes typed into as they started together, none
ran the line. The shell is the pane's foreground process from the moment it
starts, so that alone says nothing; a pane is ready once it is idle at the
shell with the cursor past column 0, which is the prompt having been drawn.
Each pane gets a single line, the adopted pane's `cd` and `claude --resume`
joined with `;`, because a second line sent during startup was lost where
the first ran. A pane that hasn't drawn its prompt within two minutes is
given up on.

Starting a process is what costs: 70–100ms from Git Bash under endpoint
protection, and 400–800ms for a psmux call the server answers. So restore
reads the layout with one `jq`, creates every session, window and pane
before waiting on any, applies a layout string only to a window of more than
one pane, and watches every pending pane with one `list-panes -a` per poll.
Against a real boot of a three-pane layout, that took the last line typed
from 12.7s to 8.2s after boot.

Most of what remains is the shells' own profiles: one alone takes 3.5s to
reach a prompt, and five starting together took 20–30s.

### Layout Forgotten When the Last psmux Pane Exits

Typing `exit` in the last pane deletes `layout.json`, so the next server boot
restores nothing; closing every pane is a choice to start over. A reboot, or
psmux killing the shell with `kill-pane` or `kill-server`, leaves the layout
for restore to rebuild. The dated copies in `~/.psmux/layouts/` are kept
either way.

[`25-psmux.ps1`](../home/dot_config/powershell/profile.d/25-psmux.ps1) does
this from PowerShell's `PowerShell.Exiting` event, which fires for `exit` and,
measured against a live server, not for either kill. psmux's own hooks cannot
do it: `pane-exited` fires for the last pane, but the server exits before the
`run-shell` it starts can finish, and psmux ends a namespace's last session
even with `exit-empty off`. The handler runs while psmux still lists the pane,
and deletes the layout only when the exiting shell is the pane's own
(`#{pane_pid}`, not a nested pwsh), the pane is the server's last, and the
layout's `namespace` names this server.

## Pane Navigation

Seamless `C-h/j/k/l` movement between Vim splits and multiplexer panes, so one
set of keys crosses both boundaries. This is a two-sided design
([`christoomey/vim-tmux-navigator`][vtn]):

- The **multiplexer side** decides, per keypress, whether the active pane runs
  Vim. If so it forwards the key _into_ Vim; otherwise it switches panes.
- The **Vim side** moves between splits, and _at a layout edge_ forwards the key
  back to the multiplexer.

Both halves must agree, or navigation can't enter Vim's splits or can't escape
them.

### Multiplexer Side: tmux

On Linux/macOS/Android the multiplexer side is the upstream
[`vim-tmux-navigator`][vtn] tmux plugin. Its `.tmux` script detects Vim by
running `ps` against the pane's tty and matching the foreground process name.
That approach has no Windows equivalent (no `ps`, no tty).

### Multiplexer Side: psmux Plugin

psmux ships no port of `vim-tmux-navigator`, so this repo provides one:
[`psmux-vim-navigator`](../home/dot_psmux/plugins/psmux-vim-navigator/plugin.conf).
It detects Vim from psmux's native `#{pane_current_command}` — Windows has no
`ps` or tty — then forwards into Vim or switches panes per keypress; the plugin
file documents the condition and bindings.

It loads from a `set -g @plugin` line, which psmux sources natively (no `ppm`
entry point, and ppm isn't wired into this config), so chezmoi just deploys the
plugin directory.

### Vim Side and the Windows Shell

The Vim side is the same [`vim-tmux-navigator`][vtn] plugin on every platform;
at a split edge it shells out via Vim's `system()` to switch panes, resolving
through the `tmux` shim psmux puts on the `PATH`. That call fails under Windows'
default `cmd.exe`, so
[`settings.vim.tmpl`](../home/private_dot_vim/private_plugin/settings.vim.tmpl)
points Vim's shell at Git Bash — the file explains why cmd.exe breaks and what
the override sets.

### Netrw C-l Caveat

Inside netrw buffers on Windows, `C-l` bells and jumps the cursor to the last
entry (`C-h/j/k` are unaffected). This is a `vim-tmux-navigator` bug: its netrw
workaround registers a `<C-l>` entry in `g:Netrw_UserMaps` whose value is a
command string, but this netrw version expects a function name there, so the
resulting mapping misfires.

Disabling the workaround is _not_ a fix: netrw has other `C-l` handling that
then wedges the key outright — strictly worse than the bell/jump. The workaround
is left enabled and the netrw quirk accepted; ordinary file buffers are
unaffected.

[tmux]: https://github.com/tmux/tmux
[psmux]: https://github.com/marlocarlo/psmux
[vtn]: https://github.com/christoomey/vim-tmux-navigator
