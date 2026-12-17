//! The commands a command string runs, read in command position: the string
//! is cut at every character that can end a command, so each fragment begins
//! where a command name would. That keeps `cat .../sops-age-key.ps1` and
//! `grep credential ...` from reading as the commands they name, while still
//! reaching `foo && sops-age-key`.

/* Quotes are cut on too, which is how `pwsh -c "sops-age-key identity"` is
 * reached. Prose inside a quoted argument then reads as a command: a refused
 * echo is recoverable and a leaked token is not. */
const SEPARATORS: &[char] = &[
    ';', '&', '|', '(', ')', '{', '}', '`', '"', '\'', '<', '>', '\n', '\r',
];

/// Words that put a command after them without being one.
const PREFIXES: &[&str] = &[
    ".", "builtin", "command", "env", "exec", "nohup", "source", "sudo", "time",
];

/// Shell keywords a command can follow within one fragment.
const KEYWORDS: &[&str] = &["!", "do", "elif", "else", "if", "then", "until", "while"];

/// Interpreters whose arguments are a command in their own right.
const SHELLS: &[&str] = &[
    "bash",
    "cmd",
    "dash",
    "ksh",
    "powershell",
    "pwsh",
    "sh",
    "zsh",
];

/// Interpreters nested deeper than this are not followed.
const MAX_DEPTH: usize = 3;

/// A command in command position, with its first two non-flag arguments.
#[derive(Debug, PartialEq, Eq)]
pub struct Invocation<'a> {
    pub binary: &'a str,
    pub subcommand: &'a str,
    pub action: &'a str,
}

/// Every command `command` runs, one per fragment that has one.
#[must_use]
pub fn invocations(command: &str) -> Vec<Invocation<'_>> {
    command
        .split(SEPARATORS)
        .filter_map(|segment| invocation(&segment.split_whitespace().collect::<Vec<_>>(), 0))
        .collect()
}

/// Every word in `command`, cut wherever a command can end as well as at
/// whitespace, so a quoted argument is a word of its own.
pub fn words(command: &str) -> impl Iterator<Item = &str> {
    command
        .split(|c: char| c.is_whitespace() || SEPARATORS.contains(&c))
        .filter(|word| !word.is_empty())
}

/// The command `words` runs, past any environment assignment, prefix word or
/// interpreter in front of it.
fn invocation<'a>(words: &[&'a str], depth: usize) -> Option<Invocation<'a>> {
    if depth > MAX_DEPTH {
        return None;
    }
    let start = words.iter().position(|word| {
        !word.contains('=') && !PREFIXES.contains(word) && !KEYWORDS.contains(word)
    })?;
    let binary = basename(words[start]);
    let rest = &words[start + 1..];
    if SHELLS.contains(&binary) {
        let command = rest.iter().position(|word| !is_flag(binary, word))?;
        return invocation(&rest[command..], depth + 1);
    }
    /* The first argument that is not a flag, which also reads PowerShell's
     * named-parameter form (`-Command credential`) correctly. */
    let mut arguments = rest.iter().copied().filter(|word| !is_flag(binary, word));
    Some(Invocation {
        binary,
        subcommand: arguments.next().unwrap_or_default(),
        action: arguments.next().unwrap_or_default(),
    })
}

/// Whether `word` is one of `binary`'s flags. PowerShell takes an en or em
/// dash for the hyphen, and cmd's switches start with a slash, which
/// elsewhere starts a path.
fn is_flag(binary: &str, word: &str) -> bool {
    word.starts_with(['-', '\u{2013}', '\u{2014}']) || (binary == "cmd" && word.starts_with('/'))
}

/// The name `word` resolves to: its last path component, without a Windows
/// launcher extension, so sops-age-key, sops-age-key.ps1 and sops-age-key.cmd are
/// one command.
fn basename(word: &str) -> &str {
    let name = word.rsplit(['/', '\\']).next().unwrap_or(word);
    [".bat", ".cmd", ".exe", ".ps1", ".sh"]
        .iter()
        .find_map(|extension| name.strip_suffix(extension))
        .unwrap_or(name)
}

#[cfg(test)]
mod tests {
    use super::{Invocation, invocations};

    fn binaries(command: &str) -> Vec<&str> {
        invocations(command)
            .into_iter()
            .map(|invocation| invocation.binary)
            .collect()
    }

    #[test]
    fn a_command_reads_as_its_binary_and_first_arguments() {
        assert_eq!(
            invocations("bw session key"),
            [Invocation {
                binary: "bw",
                subcommand: "session",
                action: "key",
            }],
        );
    }

    #[test]
    fn flags_are_not_arguments() {
        assert_eq!(
            invocations("bw --raw session -x key"),
            [Invocation {
                binary: "bw",
                subcommand: "session",
                action: "key",
            }],
        );
    }

    #[test]
    fn every_separator_starts_a_command() {
        for command in [
            "cd /tmp && sops-age-key",
            "echo hi; sops-age-key",
            "true | sops-age-key",
            "token=$(sops-age-key)",
            "echo hi\nsops-age-key",
            "echo \"sops-age-key\"",
            "echo 'sops-age-key'",
        ] {
            assert_eq!(binaries(command).last(), Some(&"sops-age-key"), "{command}");
        }
    }

    #[test]
    fn an_argument_is_not_a_command() {
        assert_eq!(
            binaries("chezmoi apply --no-tty ~/.local/bin/sops-age-key"),
            ["chezmoi"]
        );
        assert_eq!(binaries("grep -n credential sops-age-key.ps1"), ["grep"]);
    }

    #[test]
    fn environment_assignments_and_prefix_words_are_skipped() {
        assert_eq!(
            binaries("sops_age_key_file=x sudo env nohup sops-age-key"),
            ["sops-age-key"]
        );
    }

    #[test]
    fn cmd_reads_a_slash_switch_as_an_option() {
        for command in ["cmd /c sops-age-key", "cmd.exe /d /c sops-age-key"] {
            assert_eq!(binaries(command), ["sops-age-key"], "{command}");
        }
    }

    #[test]
    fn a_slash_elsewhere_starts_a_path() {
        assert_eq!(binaries("sudo /usr/bin/sops-age-key"), ["sops-age-key"]);
        assert_eq!(binaries("pwsh /home/me/sops-age-key.ps1"), ["sops-age-key"]);
    }

    #[test]
    fn a_dash_like_powershell_reads_starts_an_option() {
        for command in [
            "pwsh \u{2013}c sops-age-key",
            "pwsh \u{2014}command sops-age-key",
        ] {
            assert_eq!(binaries(command), ["sops-age-key"], "{command}");
        }
    }

    #[test]
    fn a_sourced_script_is_the_command() {
        for command in [". ~/.local/bin/sops-age-key.ps1", "source sops-age-key.sh"] {
            assert_eq!(binaries(command), ["sops-age-key"], "{command}");
        }
    }

    #[test]
    fn a_control_keyword_is_not_a_command() {
        for command in [
            "if sops-age-key; then :; fi",
            "if true; then sops-age-key; fi",
            "if false; then :; elif sops-age-key; then :; fi",
            "if false; then :; else sops-age-key; fi",
            "while sops-age-key; do :; done",
            "until sops-age-key; do :; done",
            "for x in 1; do sops-age-key; done",
            "! sops-age-key",
        ] {
            assert!(binaries(command).contains(&"sops-age-key"), "{command}");
        }
    }

    #[test]
    fn an_interpreter_reads_as_the_command_it_runs() {
        for command in [
            "bash -c sops-age-key",
            "pwsh -noprofile -c sops-age-key",
            "powershell -command sops-age-key",
        ] {
            assert_eq!(binaries(command), ["sops-age-key"], "{command}");
        }
    }

    #[test]
    fn nested_interpreters_stop_at_a_depth() {
        // Bounded so a pathological string cannot recurse without end.
        assert_eq!(binaries("sh sh sh sops-age-key"), ["sops-age-key"]);
        assert_eq!(binaries("sh sh sh sh sh sops-age-key"), Vec::<&str>::new());
    }

    #[test]
    fn a_path_and_launcher_extension_are_dropped() {
        for command in [
            "~/.local/bin/sops-age-key",
            "/data/data/com.termux/files/home/.local/bin/sops-age-key",
            "& $home/.local/bin/sops-age-key.ps1",
            r"c:\users\me\.local\bin\sops-age-key.cmd",
            "sops-age-key.exe",
            "sops-age-key.bat",
            "sops-age-key.sh",
        ] {
            assert_eq!(binaries(command), ["sops-age-key"], "{command}");
        }
    }
}
