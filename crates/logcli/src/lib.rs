//! What Termux's `logcli` does with its arguments: whether they reach Loki,
//! and so need the Grafana token, and which ones it refuses.

use std::ffi::OsString;

/// Below the Grafana address the vault gives. The `loki` data source uid is
/// provisioned, so it doesn't change.
pub const PROXY_PATH: &str = "/api/datasources/proxy/uid/loki";

/// What a run of logcli needs.
#[derive(Debug, PartialEq, Eq)]
pub enum Plan {
    /// It never reaches Loki, so it runs without asking the vault.
    Offline,
    /// It queries Loki through Grafana, with the token.
    Query,
    Refuse(String),
}

/// What `args`, the program name excluded, need.
#[must_use]
pub fn plan(args: &[OsString]) -> Plan {
    /* Compared as bytes, so an argument that isn't UTF-8 is still checked:
     * logcli would read it all the same. */
    let args: Vec<&[u8]> = args.iter().map(|arg| arg.as_encoded_bytes()).collect();
    /* Refused before anything else, so the caller learns before the vault
     * is asked for the token. */
    if args
        .iter()
        .any(|arg| *arg == b"--addr" || arg.starts_with(b"--addr="))
    {
        return Plan::Refuse(
            "--addr is set by this wrapper from the vault item, the one Grafana the token is for"
                .into(),
        );
    }
    let offline = args.first().is_none_or(|first| *first == b"help")
        || args.iter().any(|arg| {
            [
                &b"-h"[..],
                b"--help",
                b"--help-long",
                b"--help-man",
                b"--version",
            ]
            .contains(arg)
        });
    if offline { Plan::Offline } else { Plan::Query }
}

/// The environment that points logcli at Loki through the Grafana at
/// `address`, with `token`, through the proxy the environment names.
#[must_use]
pub fn environment(address: &str, token: &str) -> [(&'static str, String); 3] {
    [
        ("LOKI_ADDR", format!("{address}{PROXY_PATH}")),
        ("LOKI_BEARER_TOKEN", token.to_owned()),
        /* logcli's client ignores HTTPS_PROXY unless told to read it. */
        ("LOKI_ENV_PROXY", "true".to_owned()),
    ]
}

#[cfg(test)]
mod tests {
    use super::{Plan, environment, plan};
    use std::ffi::OsString;

    fn args(values: &[&str]) -> Vec<OsString> {
        values.iter().map(OsString::from).collect()
    }

    #[test]
    fn queries_need_the_token() {
        assert_eq!(plan(&args(&["query", "{job=\"x\"}"])), Plan::Query);
    }

    #[test]
    fn a_bare_run_prints_usage_offline() {
        assert_eq!(plan(&args(&[])), Plan::Offline);
    }

    #[test]
    fn help_runs_offline_wherever_it_appears() {
        for form in [
            &["help"][..],
            &["query", "--help"],
            &["-h"],
            &["query", "--help-long"],
            &["--help-man"],
        ] {
            assert_eq!(plan(&args(form)), Plan::Offline, "{form:?}");
        }
    }

    #[test]
    fn version_runs_offline() {
        assert_eq!(plan(&args(&["--version"])), Plan::Offline);
    }

    #[test]
    fn refuses_an_address_in_either_form() {
        /* The token is for one Grafana, so nothing the caller passes may send
         * it elsewhere. */
        for form in [
            &["query", "--addr", "https://elsewhere"][..],
            &["query", "--addr=https://elsewhere"],
        ] {
            assert!(matches!(plan(&args(form)), Plan::Refuse(_)), "{form:?}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn refuses_an_address_that_is_not_utf8() {
        /* logcli reads it as an address all the same, so dropping it before
         * the check would send the token wherever it points. */
        use std::os::unix::ffi::OsStringExt;
        let address = OsString::from_vec(b"--addr=https://elsewhere/\xff".to_vec());
        assert!(matches!(
            plan(&[OsString::from("query"), address]),
            Plan::Refuse(_)
        ));
    }

    #[test]
    fn refuses_an_address_even_beside_help() {
        assert!(matches!(
            plan(&args(&["--help", "--addr=https://elsewhere"])),
            Plan::Refuse(_)
        ));
    }

    #[test]
    fn points_logcli_at_loki_through_grafana() {
        assert!(environment("https://grafana.example", "t0k").contains(&(
            "LOKI_ADDR",
            "https://grafana.example/api/datasources/proxy/uid/loki".to_owned()
        )));
    }

    #[test]
    fn sends_the_token_as_a_bearer_credential() {
        assert!(
            environment("https://grafana.example", "t0k")
                .contains(&("LOKI_BEARER_TOKEN", "t0k".to_owned()))
        );
    }

    #[test]
    fn takes_the_proxy_from_the_environment() {
        assert!(
            environment("https://grafana.example", "t0k")
                .contains(&("LOKI_ENV_PROXY", "true".to_owned()))
        );
    }
}
