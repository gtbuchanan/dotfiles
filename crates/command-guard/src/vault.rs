//! Commands that print a vault secret onto stdout, where it becomes a
//! permanent part of the transcript.

use crate::denial::Denial;
use crate::parse::Invocation;

/* Each vault family is an allowlist of its non-emitting subcommands, so a
 * subcommand added upstream is refused until someone has looked at it. An
 * empty subcommand is on none of them: hass-vault, bw-session-windows and
 * sops-age-key all default to the one that prints. bw is a denylist instead,
 * since an allowlist would refuse `bw sync`, `bw generate` and the rest for
 * no secrecy gain, and friction with no payoff teaches an agent to route
 * around a guard. create and edit print the item they wrote, and receive
 * prints a Send's contents. */
const HASS_VAULT_SAFE: &[&str] = &["check", "refresh", "reset", "status"];
const BW_SESSION_SAFE: &[&str] = &["check", "lock", "reset", "status"];
const SOPS_AGE_KEY_SAFE: &[&str] = &["check"];
const GRAFANA_VAULT_SAFE: &[&str] = &["check", "refresh", "reset", "status"];
const BW_EMITS: &[&str] = &[
    "create", "edit", "export", "get", "list", "login", "receive", "serve", "unlock",
];

/// The reason to refuse `invocation` for the secret it would print.
#[must_use]
pub fn verdict(invocation: &Invocation) -> Option<Denial> {
    let Invocation {
        binary,
        subcommand,
        action,
    } = *invocation;
    let unless_safe = |safe: &[&str], denial| (!safe.contains(&subcommand)).then_some(denial);
    match binary {
        "hass-vault" => unless_safe(HASS_VAULT_SAFE, Denial::HassVault),
        "bw-session-windows" => unless_safe(BW_SESSION_SAFE, Denial::BwSessionHelper),
        "sops-age-key" => unless_safe(SOPS_AGE_KEY_SAFE, Denial::SopsAgeKey),
        "grafana-vault" => unless_safe(GRAFANA_VAULT_SAFE, Denial::GrafanaVault),
        "bwbio" => Some(Denial::Bwbio),
        "ssh-askpass" | "ssh-askpass-bw" | "ssh-askpass-termux" => Some(Denial::Askpass),
        /* `bw session` is the wrapper's own subcommand, managing the cached
         * session, with an allowlist beneath it like the bw-session-windows
         * helper's. */
        "bw" if subcommand == "session" => {
            (!BW_SESSION_SAFE.contains(&action)).then_some(Denial::BwSession)
        }
        "bw" => BW_EMITS.contains(&subcommand).then_some(Denial::BwEmits),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::verdict;
    use crate::denial::Denial;
    use crate::parse::invocations;

    fn decide(command: &str) -> Option<Denial> {
        invocations(command).iter().find_map(verdict)
    }

    fn assert_allowed(command: &str) {
        assert_eq!(decide(command), None, "expected an allow: {command}");
    }

    #[test]
    fn hass_vault_bare_is_refused() {
        // The default subcommand is `credential`.
        assert_eq!(decide("hass-vault"), Some(Denial::HassVault));
    }

    #[test]
    fn hass_vault_credential_is_refused() {
        assert_eq!(decide("hass-vault credential"), Some(Denial::HassVault));
    }

    #[test]
    fn hass_vault_diagnostics_are_allowed() {
        for command in [
            "hass-vault check",
            "hass-vault status",
            "hass-vault refresh",
            "hass-vault reset",
        ] {
            assert_allowed(command);
        }
    }

    #[test]
    fn hass_cli_is_left_alone() {
        // The wrapper resolves the credential in a process the hook never sees.
        assert_allowed("hass-cli state get sun.sun");
    }

    #[test]
    fn bw_session_helper_get_is_refused() {
        assert_eq!(decide("bw-session-windows"), Some(Denial::BwSessionHelper));
        assert_eq!(
            decide("bw-session-windows get"),
            Some(Denial::BwSessionHelper)
        );
    }

    #[test]
    fn bw_session_helper_diagnostics_are_allowed() {
        for command in [
            "bw-session-windows check",
            "bw-session-windows status",
            "bw-session-windows lock",
            "bw-session-windows reset",
        ] {
            assert_allowed(command);
        }
    }

    #[test]
    fn sops_age_key_bare_is_refused() {
        // sops invokes it bare, so the default subcommand is the one that prints.
        assert_eq!(decide("sops-age-key"), Some(Denial::SopsAgeKey));
    }

    #[test]
    fn sops_age_key_identity_is_refused() {
        assert_eq!(decide("sops-age-key identity"), Some(Denial::SopsAgeKey));
    }

    #[test]
    fn sops_age_key_check_is_allowed() {
        assert_allowed("sops-age-key check");
    }

    #[test]
    fn grafana_vault_credential_is_refused() {
        assert_eq!(
            decide("grafana-vault credential"),
            Some(Denial::GrafanaVault)
        );
    }

    #[test]
    fn grafana_vault_bare_is_refused() {
        // It prints usage today, but an allowlist refuses what it has not vetted.
        assert_eq!(decide("grafana-vault"), Some(Denial::GrafanaVault));
    }

    #[test]
    fn grafana_vault_diagnostics_are_allowed() {
        for command in [
            "grafana-vault check",
            "grafana-vault status",
            "grafana-vault refresh",
            "grafana-vault reset",
        ] {
            assert_allowed(command);
        }
    }

    #[test]
    fn bwbio_is_refused() {
        assert_eq!(decide("bwbio"), Some(Denial::Bwbio));
    }

    #[test]
    fn the_askpass_binary_is_refused() {
        assert_eq!(decide("ssh-askpass"), Some(Denial::Askpass));
    }

    #[test]
    fn askpass_helpers_are_refused() {
        for command in ["ssh-askpass-bw", "ssh-askpass-termux"] {
            assert_eq!(decide(command), Some(Denial::Askpass), "{command}");
        }
    }

    #[test]
    fn bw_subcommands_that_emit_secrets_are_refused() {
        for command in [
            "bw get password ha",
            "bw list items --search ha",
            "bw export --format json",
            "bw unlock --raw",
            "bw login --apikey",
            "bw serve",
            "bw create item eyj",
            "bw edit item 1 eyj",
            "bw receive https://send.example/x",
        ] {
            assert_eq!(decide(command), Some(Denial::BwEmits), "{command}");
        }
    }

    #[test]
    fn bw_subcommands_that_do_not_emit_secrets_are_allowed() {
        for command in ["bw status", "bw sync", "bw lock", "bw generate", "bw"] {
            assert_allowed(command);
        }
    }

    #[test]
    fn bw_session_key_is_refused() {
        for command in ["bw session key", "bw session", "bw session frobnicate"] {
            assert_eq!(decide(command), Some(Denial::BwSession), "{command}");
        }
    }

    #[test]
    fn bw_session_cache_commands_are_allowed() {
        for command in [
            "bw session check",
            "bw session status",
            "bw session lock",
            "bw session reset",
        ] {
            assert_allowed(command);
        }
    }

    #[test]
    fn a_binary_is_matched_whole_not_by_prefix() {
        assert_allowed("bwrap --version");
        assert_allowed("hass-vaultx credential");
    }
}
