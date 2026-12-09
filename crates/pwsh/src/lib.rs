//! How Termux's `pwsh` launches PowerShell's glibc build.
#![cfg(unix)]

use std::ffi::OsStr;
use std::path::Path;
use std::process::Command;

/// Whether `args` start the interactive REPL: stdin is a terminal, and no
/// flag runs something and exits, or `-NoExit` comes before the one that
/// does. Everything after `-Command` or `-File` belongs to the command or
/// the script, so a flag there is not PowerShell's. A case this doesn't
/// recognise counts as the REPL, which only costs proot's startup time,
/// where the reverse would leave the REPL without a writable `/tmp`.
#[must_use]
pub fn interactive(args: &[impl AsRef<OsStr>], stdin_is_terminal: bool) -> bool {
    let flags: Vec<String> = args
        .iter()
        .map(|arg| {
            let arg = arg.as_ref().to_string_lossy().to_ascii_lowercase();
            match arg.strip_prefix("--") {
                Some(rest) => format!("-{rest}"),
                None => arg,
            }
        })
        .collect();
    let runs = |flag: &&String| {
        matches!(
            flag.as_str(),
            "-c" | "-command"
                | "-cwa"
                | "-commandwithargs"
                | "-f"
                | "-file"
                | "-e"
                | "-ec"
                | "-v"
                | "-version"
                | "-h"
                | "-help"
                | "-?"
        ) || flag.starts_with("-encoded")
    };
    /* PowerShell takes any unambiguous prefix, and `-noe` is the shortest
     * that names nothing else. */
    let noexits =
        |flag: &String| flag.len() >= "-noe".len() && "-noexit".starts_with(flag.as_str());
    let before_run = flags.iter().take_while(|flag| !runs(flag));
    let noexit = before_run.clone().any(noexits);
    let run = before_run.count() < flags.len();
    stdin_is_terminal && (noexit || !run)
}

/// PowerShell at `binary` with `args`, run directly or, for the REPL, under
/// proot with `tmp` overlaid onto `/tmp`.
#[must_use]
pub fn launch(
    prefix: &Path,
    binary: &Path,
    tmp: &Path,
    args: &[impl AsRef<OsStr>],
    interactive: bool,
) -> Command {
    /* The REPL's PSReadLine takes a named mutex, for which CoreCLR creates
     * a directory under /tmp, a path it hardcodes, and Termux's /tmp is
     * unwritable. proot costs startup time, so only the REPL pays it. */
    let mut command = if interactive {
        let mut overlay = tmp.as_os_str().to_owned();
        overlay.push(":/tmp");
        let mut proot = Command::new(prefix.join("bin/proot"));
        proot.arg("-b").arg(overlay).arg(binary);
        proot
    } else {
        Command::new(binary)
    };
    /* termux-exec's bionic preload breaks the glibc loader. .NET looks for
     * terminfo at glibc's paths, and without it PSReadLine can't place the
     * cursor and repaints each line after the last. */
    command
        .args(args)
        .env_remove("LD_PRELOAD")
        .env("TERMINFO", prefix.join("share/terminfo"));
    command
}

#[cfg(test)]
mod tests {
    use super::{interactive, launch};
    use std::path::Path;

    const NONE: [&str; 0] = [];

    fn argv(command: &std::process::Command) -> Vec<String> {
        std::iter::once(command.get_program())
            .chain(command.get_args())
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn starts_the_repl_at_a_terminal() {
        assert!(interactive(&NONE, true));
    }

    #[test]
    fn runs_piped_stdin_directly() {
        assert!(!interactive(&NONE, false));
    }

    #[test]
    fn runs_a_command_or_file_directly_in_any_case() {
        for flag in [
            "-c",
            "-Command",
            "-COMMAND",
            "-f",
            "-File",
            "-file",
            "-e",
            "-ec",
            "-EncodedCommand",
            "-encodedcommand",
        ] {
            assert!(!interactive(&[flag, "x"], true), "{flag}");
        }
    }

    #[test]
    fn keeps_the_repl_with_noexit_before_the_command() {
        assert!(interactive(&["-NoExit", "-c", "x"], true));
    }

    #[test]
    fn keeps_the_repl_with_any_unambiguous_noexit() {
        for flag in ["-noe", "-NoEx", "-noexi"] {
            assert!(interactive(&[flag, "-c", "x"], true), "{flag}");
        }
    }

    #[test]
    fn reads_no_noexit_into_a_shorter_prefix() {
        assert!(!interactive(&["-no", "-c", "x"], true));
    }

    #[test]
    fn runs_the_other_run_and_exit_flags_directly() {
        for flag in [
            "-cwa",
            "-CommandWithArgs",
            "-v",
            "-Version",
            "-h",
            "-Help",
            "-?",
        ] {
            assert!(!interactive(&[flag], true), "{flag}");
        }
    }

    #[test]
    fn reads_double_dash_flags() {
        assert!(!interactive(&["--command", "x"], true));
        assert!(interactive(&["--noexit", "--command", "x"], true));
    }

    #[test]
    fn keeps_the_repl_for_a_flag_value() {
        assert!(interactive(&["-ExecutionPolicy", "Bypass"], true));
    }

    #[test]
    fn reads_no_flags_inside_the_command() {
        assert!(!interactive(&["-c", "echo", "-noexit"], true));
    }

    #[test]
    fn runs_the_binary_directly_outside_the_repl() {
        let command = launch(
            Path::new("/termux"),
            Path::new("/ps/pwsh"),
            Path::new("/termux/tmp"),
            &["-c", "x"],
            false,
        );
        assert_eq!(argv(&command), ["/ps/pwsh", "-c", "x"]);
    }

    #[test]
    fn overlays_a_writable_tmp_for_the_repl() {
        let command = launch(
            Path::new("/termux"),
            Path::new("/ps/pwsh"),
            Path::new("/termux/tmp"),
            &["-NoLogo"],
            true,
        );
        assert_eq!(
            argv(&command),
            [
                "/termux/bin/proot",
                "-b",
                "/termux/tmp:/tmp",
                "/ps/pwsh",
                "-NoLogo"
            ]
        );
    }

    #[test]
    fn keeps_termux_exec_out_of_the_glibc_process() {
        for repl in [false, true] {
            let command = launch(
                Path::new("/termux"),
                Path::new("/ps/pwsh"),
                Path::new("/termux/tmp"),
                &NONE,
                repl,
            );
            assert!(
                command
                    .get_envs()
                    .any(|(key, value)| key == "LD_PRELOAD" && value.is_none()),
                "repl: {repl}"
            );
        }
    }

    #[test]
    fn points_terminfo_at_termux() {
        let command = launch(
            Path::new("/termux"),
            Path::new("/ps/pwsh"),
            Path::new("/termux/tmp"),
            &NONE,
            false,
        );
        assert!(
            command.get_envs().any(|(key, value)| key == "TERMINFO"
                && value == Some("/termux/share/terminfo".as_ref())),
            "{:?}",
            command.get_envs().collect::<Vec<_>>()
        );
    }
}
