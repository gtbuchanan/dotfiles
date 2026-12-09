//! Commands that end PowerShell processes by name, which reaches every pwsh
//! on the machine: other agent sessions, the user's terminals, the harness's
//! own shell host. So do commands that end processes matching a pattern,
//! which reaches pwsh without naming it. Reaping one by pid stays allowed.

use crate::denial::Denial;
use crate::parse::{Invocation, words};

const KILLERS: &[&str] = &[
    "kill",
    "killall",
    "pkill",
    "spps",
    "stop-process",
    "taskkill",
];
const METHOD_INVOKERS: &[&str] = &["invoke-cimmethod", "invoke-wmimethod"];

/// The commands whose name argument is a regex: killall's only with `-r`,
/// but reading it as one regardless refuses more, never less.
const REGEX_MATCHERS: &[&str] = &["killall", "pgrep", "pkill"];
const GLOB: &[char] = &['*', '?', '['];
/// What a regex adds to a glob's wildcards.
const REGEX: &[char] = &['.', '+', '^', '$', '\\'];

/// The reason to refuse `command`, which runs `invocations`, for the
/// PowerShell processes it would end.
///
/// The verb alone is no offence: what refuses it is a PowerShell process
/// named anywhere in the command, as an argument or in another fragment
/// (`Get-Process pwsh | Stop-Process`). A method call never puts a verb in
/// command position, so `.Kill(` matches anywhere; `Terminate` is an
/// ordinary word, so it counts only when a method invoker runs.
///
/// A pattern anywhere in a terminating command refuses it too, read as a
/// glob unless a regex matcher runs. A word that starts with `$` is a
/// variable, so `$pids[0]` is no pattern.
#[must_use]
pub fn verdict(command: &str, invocations: &[Invocation]) -> Option<Denial> {
    let names_powershell = command.contains("pwsh") || command.contains("powershell");
    let runs = |binaries: &[&str]| {
        invocations
            .iter()
            .any(|invocation| binaries.contains(&invocation.binary))
    };
    let terminates = runs(KILLERS)
        || command.contains(".kill(")
        || command.contains(".kill (")
        || (runs(METHOD_INVOKERS) && command.contains("terminate"));
    let regex = runs(REGEX_MATCHERS);
    let names_a_pattern = words(command)
        .filter(|word| !word.starts_with('$'))
        .any(|word| word.contains(GLOB) || (regex && word.contains(REGEX)));
    match (terminates, names_powershell, names_a_pattern) {
        (true, true, _) => Some(Denial::Termination),
        (true, false, true) => Some(Denial::PatternTermination),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::verdict;
    use crate::denial::Denial;
    use crate::parse::invocations;

    fn decide(command: &str) -> Option<Denial> {
        verdict(command, &invocations(command))
    }

    fn assert_allowed(command: &str) {
        assert_eq!(decide(command), None, "expected an allow: {command}");
    }

    #[test]
    fn a_name_targeted_powershell_kill_is_refused() {
        for command in [
            "stop-process -name pwsh",
            "taskkill /im pwsh.exe /f",
            "get-process pwsh | stop-process",
            "spps -name powershell",
            "pkill -f pwsh",
            "killall pwsh",
            "kill $(pgrep pwsh)",
        ] {
            assert_eq!(decide(command), Some(Denial::Termination), "{command}");
        }
    }

    #[test]
    fn a_kill_method_call_on_powershell_is_refused() {
        assert_eq!(
            decide("(get-process pwsh).kill()"),
            Some(Denial::Termination)
        );
        assert_eq!(
            decide("(get-process pwsh).kill ()"),
            Some(Denial::Termination)
        );
    }

    #[test]
    fn a_terminate_method_invoked_on_powershell_is_refused() {
        for command in [
            "get-ciminstance win32_process | invoke-cimmethod -methodname terminate # pwsh",
            "gwmi win32_process | invoke-wmimethod -name terminate # pwsh",
        ] {
            assert_eq!(decide(command), Some(Denial::Termination), "{command}");
        }
    }

    #[test]
    fn terminate_without_a_method_invoker_is_allowed() {
        assert_allowed("echo terminate pwsh");
    }

    #[test]
    fn a_pid_targeted_kill_is_allowed() {
        for command in [
            "stop-process -id 4321",
            "taskkill /pid 4321",
            "kill 4321",
            "kill -9 4321",
        ] {
            assert_allowed(command);
        }
    }

    #[test]
    fn killing_something_other_than_powershell_is_allowed() {
        assert_allowed("pkill -f node");
        assert_allowed("taskkill /im chrome.exe");
    }

    #[test]
    fn a_kill_by_glob_is_refused() {
        for command in [
            "stop-process -name pw*",
            "taskkill /im pw*.exe /f",
            "get-process pw? | stop-process",
            "spps -name pws[h]",
            "(get-process p*).kill()",
        ] {
            assert_eq!(
                decide(command),
                Some(Denial::PatternTermination),
                "{command}"
            );
        }
    }

    #[test]
    fn a_kill_by_regex_is_refused() {
        for command in [
            "pkill -f 'pw.h'",
            "kill $(pgrep '^pw')",
            "killall -r 'pws+'",
            "pkill 'pws$'",
            r"pkill 'pw\wh'",
        ] {
            assert_eq!(
                decide(command),
                Some(Denial::PatternTermination),
                "{command}"
            );
        }
    }

    #[test]
    fn a_pattern_that_kills_nothing_is_allowed() {
        assert_allowed("get-process pw*");
        assert_allowed("pgrep -f 'pw.h'");
    }

    #[test]
    fn a_kill_by_an_indexed_variable_is_allowed() {
        assert_allowed("stop-process -id $pids[0]");
    }

    #[test]
    fn a_dot_in_an_exact_name_is_allowed_outside_a_regex() {
        assert_allowed("taskkill /im chrome.exe");
    }

    #[test]
    fn naming_the_guarded_verbs_without_running_them_is_allowed() {
        for command in [
            "grep -rn stop-process home/",
            "cat home/dot_claude/deny-pwsh-kill.ps1",
            "git log --oneline --grep pwsh-kill",
        ] {
            assert_allowed(command);
        }
    }
}
