//! The decision on one command string. It sees the command the agent asked
//! to run, never what that command spawns, and is no sandbox: a determined
//! caller can obfuscate past any string matcher. It guards against the
//! accident.

pub use crate::denial::Denial;
use crate::{parse, termination, vault};

/// The reason to refuse `command`, or `None` to let it run.
#[must_use]
pub fn decide(command: &str) -> Option<Denial> {
    /* Folded once, before parsing: PowerShell resolves command names
     * case-insensitively, so a case-sensitive guard has a one-keystroke
     * bypass. */
    let command = command.to_lowercase();
    let invocations = parse::invocations(&command);
    invocations
        .iter()
        .find_map(vault::verdict)
        .or_else(|| termination::verdict(&command, &invocations))
}

#[cfg(test)]
mod tests {
    use super::{Denial, decide};

    fn assert_allowed(command: &str) {
        assert_eq!(decide(command), None, "expected an allow: {command}");
    }

    #[test]
    fn a_vault_command_anywhere_in_command_position_is_refused() {
        for command in [
            "HASS_VAULT_INSTANCE=parents hass-vault",
            "cd /tmp && hass-vault credential",
            r#"pwsh -c "hass-vault credential""#,
            r"C:\Users\me\.local\bin\hass-vault.cmd credential",
        ] {
            assert_eq!(decide(command), Some(Denial::HassVault), "{command}");
        }
    }

    #[test]
    fn a_powershell_kill_is_refused() {
        assert_eq!(
            decide("Get-Process pwsh | Stop-Process"),
            Some(Denial::Termination)
        );
    }

    #[test]
    fn case_does_not_change_the_verdict() {
        assert_eq!(decide("STOP-PROCESS -NAME PWSH"), Some(Denial::Termination));
        assert_eq!(decide("Hass-Vault Credential"), Some(Denial::HassVault));
        assert_eq!(decide("BW SESSION KEY"), Some(Denial::BwSession));
    }

    #[test]
    fn a_diagnostic_behind_an_environment_assignment_is_allowed() {
        assert_allowed("HASS_VAULT_INSTANCE=parents hass-vault check");
    }

    #[test]
    fn reading_or_searching_these_files_is_allowed() {
        for command in [
            "cat home/dot_claude/deny-unsafe-commands",
            "cat home/dot_local/bin/hass-vault.ps1",
            "grep -n credential home/dot_local/bin/hass-vault.ps1",
            "chezmoi apply --no-tty ~/.local/bin/hass-vault",
        ] {
            assert_allowed(command);
        }
    }

    #[test]
    fn prose_inside_quotes_reads_as_a_command() {
        /* The cost of cutting on quotes: a refused echo is recoverable and a
         * leaked token is not. */
        assert_eq!(
            decide(r#"echo "hass-vault credential is forbidden""#),
            Some(Denial::HassVault)
        );
    }
}
