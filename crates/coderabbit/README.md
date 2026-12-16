# coderabbit

Windows forwarder that runs the CodeRabbit CLI installed inside WSL, since the CLI has no Windows build. It builds to `coderabbit.exe`; on other targets it exits 1.

## Arguments reach the CLI unparsed

`wsl <command> <args>` joins its arguments into a line that the Linux shell splits again, and a `.bat` wrapper adds cmd's re-parse, where `|`, `&`, `<` and `>` become operators. An executable receives its arguments already split, and the forwarder calls `wsl.exe --exec` with a fixed `sh -c` script that execs `$HOME/.local/bin/coderabbit "$@"`. Each argument arrives as one.

## Repository handoff from Windows

A linked worktree's `.git` file names its gitdir in Windows form, which git inside WSL cannot resolve. The forwarder runs `git rev-parse --show-toplevel --absolute-git-dir` on the Windows side and sets `GIT_WORK_TREE` and `GIT_DIR` for the CLI. `WSLENV` marks both with `/p`, so WSL translates the paths to Linux form as the process starts. Any `WSLENV` the caller already set is kept, and an empty one counts as unset. Outside a work tree, including inside a `.git` directory, the forwarder sets none of these.

## Interrupts

Ctrl+C reaches every process on the console. With the default handler the forwarder would die at once and return the prompt while `wsl.exe` still waits on the CLI's cleanup. The forwarder installs a no-op handler, so it keeps waiting, `wsl.exe` passes the interrupt on, and the exit status is the CLI's. If the handler cannot be installed, the default behavior returns.

## Exit status

The CLI's status passes through, or 1 when WSL reports none. If `wsl.exe` cannot run, the forwarder exits 127.

The CLI install and the Claude Code plugin are covered in [`docs/coderabbit.md`](https://github.com/gtbuchanan/dotfiles/blob/main/docs/coderabbit.md).
