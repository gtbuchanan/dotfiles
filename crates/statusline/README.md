# statusline

Renders the powerline-style bar a coding agent shows under its prompt: model, project directory, worktree, git state, context-window usage and, optionally, session cost. The agent pipes its session payload as JSON to stdin and the binary prints one line of ANSI to stdout.

## Invocation

```text
statusline <agent> [--cost]
```

`claude` is the only agent. An unknown agent prints usage and exits 2. Claude Code runs `~/.local/bin/statusline claude`, as `settings.json.tmpl` configures.

A payload that is missing fields, or isn't JSON, still renders, since every field has a default. The glyphs are Nerd Font icons, so the terminal needs one (see [docs/nerd-font.md](https://github.com/gtbuchanan/dotfiles/blob/main/docs/nerd-font.md)).

## Cost segment gate

`--cost` appends the session's `cost.total_cost_usd`, to the cent. On a usage-billed host the figure is spend. On a subscription host the same number is a notional API price that would read as spend that never happens. `settings.json.tmpl` passes `--cost` for the `ewn` hosttype only. The flag is an argument rather than a hosttype check inside the binary, so the tests reach both branches from one build. See [docs/claude-code.md](https://github.com/gtbuchanan/dotfiles/blob/main/docs/claude-code.md#claude-code-statusline-cost-segment).

## Segment rules

1. The project name is the directory holding a `.worktrees` directory when the path runs through one, else the path's last component. It comes from the payload's `worktree.original_cwd` when present, else `workspace.project_dir`.
1. The worktree segment drops the `<repo>.` prefix worktrunk's layout adds, and disappears when it only repeats the branch name, in which case the branch segment takes a tree icon instead.
1. A linked worktree the agent didn't create takes its name from the branch.
1. Claude Code prefixes the branches of the worktrees it makes with `worktree-` and writes `/` as `+`; the bar undoes both.
1. The context segment is green below 70%, yellow from 70% and red from 90%.

## Cost of a render

The agent runs the binary on every update of every open session, and on Windows under endpoint protection each process start can take up to a second. A render therefore starts no process but git, and git at most twice, on a cache miss: one `rev-parse` for the git directories and one `status` call, run with `--no-optional-locks` so it never takes the index lock from the git the user is running.

The status is cached for five seconds in the temp directory, in `statusline-git-<cwd>`, keyed by the payload's `cwd` so an entry always holds the status of the directory it names. The cwd is escaped reversibly into the file name, and one too long for a file name keeps its head and ends in a hash. An entry that doesn't parse counts as a miss. The cache sits at a predictable path in a shared directory, so the write replaces the file instead of writing through a symlink another user may have planted.
