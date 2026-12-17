# pwsh

Termux's `pwsh` launcher. Microsoft ships PowerShell for Linux only as a glibc build, none for Termux's bionic. The Termux DSC document installs the pinned release into `~/.local/share/powershell/release` and patches the binary to glibc-runner's loader; this launcher runs `release/pwsh` with the caller's arguments. It replaces itself with that process, so signals and exit codes pass through.

## What the launcher changes

- It removes `LD_PRELOAD`, because termux-exec's bionic preload breaks the glibc loader.
- It sets `TERMINFO` to `$PREFIX/share/terminfo`. .NET looks for terminfo at glibc's paths, and without it PSReadLine cannot place the cursor and repaints each line after the last.
- For the interactive REPL only, it runs PowerShell under `proot` with `$TMPDIR` (default `$PREFIX/tmp`) bound onto `/tmp`. PSReadLine takes a named mutex, for which CoreCLR creates a directory under `/tmp`, a path it hardcodes, and Termux's `/tmp` is unwritable. proot costs startup time, so everything else runs the binary directly.

## When pwsh counts as interactive

`interactive` in `src/lib.rs` returns true when stdin is a terminal and no flag runs something and exits, or `-NoExit` comes before the one that does. It reads `-Command`, `-CommandWithArgs`, `-File`, `-EncodedCommand`, `-Version` and `-Help` with their short forms, any unambiguous prefix of `-NoExit` from `-noe`, and `--` spellings, all case-insensitively. Everything after `-Command` or `-File` belongs to the command or script, not to PowerShell. A case it does not recognize counts as the REPL: that costs only proot's startup, where the reverse would leave the REPL without a writable `/tmp`.

## Platform and failure modes

Termux only; elsewhere the binary reports that and exits 1. It exits 127 when the home directory is unknown, and the `exec` of a missing binary exits 127 as well, 126 when the binary cannot be executed. Termux's prefix comes from `dotfiles-termux`.
