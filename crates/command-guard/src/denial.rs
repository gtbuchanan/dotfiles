//! Why a command is refused, in the words the agent reads.

/// Why a command is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Denial {
    Askpass,
    BwEmits,
    BwSession,
    BwSessionHelper,
    Bwbio,
    GrafanaVault,
    HassVault,
    PatternTermination,
    SopsAgeKey,
    Termination,
    UnreadablePayload,
}

impl Denial {
    /// What the agent reads: why the command is refused, and what to run
    /// instead. A refusal that names no alternative invites a workaround.
    #[must_use]
    pub fn reason(self) -> &'static str {
        match self {
            Self::Askpass => {
                "Blocked: this is an SSH_ASKPASS helper. It writes a passphrase to stdout, \
                 which is how ssh reads one, so running it by hand puts that passphrase into \
                 the transcript. It is meant to be invoked by ssh, never directly."
            }
            Self::BwEmits => {
                "Blocked: this bw subcommand writes vault contents to stdout (an item \
                 password, item JSON carrying custom fields, a full export, or a session key), \
                 which would persist in the transcript. bw status, sync and lock are \
                 unaffected. If a secret genuinely has to be read, ask the user to read it out \
                 of band rather than through this session."
            }
            Self::BwSession => {
                "Blocked: bw session key prints the Bitwarden session key, which decrypts the \
                 whole vault and would persist in the transcript. Run bw itself (the wrapper \
                 hands it the session in its own process) or use bw session check, status, \
                 lock or reset, none of which emits a value."
            }
            Self::BwSessionHelper => {
                "Blocked: this prints the Bitwarden session key, which decrypts the whole \
                 vault and would persist in the transcript. A bare invocation is the get \
                 subcommand: it is the default. Use check for whether the cache is warm, or \
                 status for how long it has left; neither emits a value."
            }
            Self::Bwbio => {
                "Blocked: this performs a biometric unlock and prints the resulting Bitwarden \
                 session key, which decrypts the whole vault and would persist in the \
                 transcript. It exists for bw-session-windows.ps1 to read; use that script's \
                 status subcommand to inspect the cache instead."
            }
            Self::GrafanaVault => {
                "Blocked: this would print the Grafana service-account token that reads \
                 Loki, which would persist in the transcript. The logcli and promtool \
                 wrappers resolve it in their own process: run them directly, or diagnose \
                 with vault grafana check (does it resolve) and vault grafana status (is \
                 anything cached), neither of which emits the token."
            }
            Self::HassVault => {
                "Blocked: this prints the Home Assistant long-lived token in full, putting a \
                 credential into the transcript permanently. It exists for the hass-cli \
                 wrapper to read, not for a human or an agent. Run hass-cli directly (the \
                 wrapper supplies the credential inside its own process) or diagnose with \
                 vault hass check (do credentials resolve) and vault hass status (is anything \
                 cached) on Termux, or hass-vault check and hass-vault status on Windows, none \
                 of which emits a value. Note that a bare hass-vault is the credential \
                 subcommand: it is the default."
            }
            Self::PatternTermination => {
                "Blocked: this ends processes matching a pattern, which can reach PowerShell \
                 processes without naming them (the pwsh hosts of other agent sessions, \
                 terminals the user has open, and the harness's own shell host). Kill by an \
                 exact pid instead: find the one you started (from the job you launched, or \
                 by filtering the process list on its command line) and target it with \
                 kill <pid>, Stop-Process -Id <pid>, or taskkill /PID <pid>."
            }
            Self::SopsAgeKey => {
                "Blocked: this prints the SOPS age identity, which decrypts every secret \
                 encrypted to it and would persist in the transcript. It exists for sops to \
                 read through SOPS_AGE_KEY_CMD: run sops itself, or diagnose with sops-age-key \
                 check, which reports how many identities resolved without emitting one. Note \
                 that a bare sops-age-key is the identity subcommand: it is the default."
            }
            Self::Termination => {
                "Blocked: this ends PowerShell processes by name rather than by pid, which \
                 reaches every matching process on the machine (the pwsh hosts of other agent \
                 sessions, terminals the user has open, and the harness's own shell host), \
                 not only the one you meant. To reap something you started, find its pid \
                 (from the job you launched, or by filtering Get-CimInstance Win32_Process on \
                 the command line) and target that: Stop-Process -Id <pid>, or taskkill /PID \
                 <pid>."
            }
            /* Refused rather than let through: a guard that cannot read the
             * command cannot tell whether it prints a secret. */
            Self::UnreadablePayload => {
                "Blocked: the command guard could not read this tool call's payload as \
                 JSON, so it cannot tell whether the command prints a secret. Rewrite the \
                 command without unusual characters (an unpaired surrogate, for one); if \
                 the refusal persists, tell the user the guard is rejecting valid calls."
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Denial;

    #[test]
    fn a_hass_vault_deny_names_the_windows_diagnostics() {
        let reason = Denial::HassVault.reason();
        assert!(reason.contains("hass-vault check"), "{reason}");
        assert!(reason.contains("hass-vault status"), "{reason}");
    }

    #[test]
    fn a_hass_vault_deny_names_the_termux_diagnostics() {
        let reason = Denial::HassVault.reason();
        assert!(reason.contains("vault hass check"), "{reason}");
        assert!(reason.contains("vault hass status"), "{reason}");
    }

    #[test]
    fn a_grafana_vault_deny_names_the_vault_diagnostics() {
        let reason = Denial::GrafanaVault.reason();
        assert!(reason.contains("vault grafana check"), "{reason}");
        assert!(reason.contains("vault grafana status"), "{reason}");
    }

    #[test]
    fn a_pattern_termination_deny_names_the_pid_form() {
        let reason = Denial::PatternTermination.reason();
        assert!(reason.contains("Stop-Process -Id"), "{reason}");
    }

    #[test]
    fn a_termination_deny_names_the_pid_form() {
        let reason = Denial::Termination.reason();
        assert!(reason.contains("Stop-Process -Id"), "{reason}");
    }
}
