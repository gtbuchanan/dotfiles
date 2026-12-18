//! What Termux's `promtool` does with its arguments. promtool reads neither
//! the server nor credentials from the environment, so a query's command line
//! is rewritten instead:
//!
//! - `promtool query instant|range|series|labels ...` takes the proxy as the
//!   positional server, after the subcommand;
//! - `promtool query analyze ...` takes it as `--server`.
//!
//! The subcommand must come first. Everything else promtool does works on
//! local files and passes through untouched, without asking the vault.

use std::ffi::{OsStr, OsString};

/// Below the Grafana address the vault gives. The `prometheus` data source
/// uid is provisioned, so it doesn't change.
pub const PROXY_PATH: &str = "/api/datasources/proxy/uid/prometheus";

/// What a run of promtool needs.
#[derive(Debug, PartialEq, Eq)]
pub enum Plan {
    /// Not a query, so it runs as given.
    PassThrough,
    /// A query of Prometheus through Grafana, with the token.
    Query,
    Refuse(String),
}

/// What `args`, the program name excluded, need.
#[must_use]
pub fn plan(args: &[OsString]) -> Plan {
    /* Compared as bytes, so an argument that isn't UTF-8 is still checked and
     * still counted: promtool would read it all the same. */
    let args: Vec<&[u8]> = args.iter().map(|arg| arg.as_encoded_bytes()).collect();
    let is_query = matches!(
        args[..],
        [
            b"query",
            b"instant" | b"range" | b"series" | b"labels" | b"analyze",
            ..
        ]
    ) && !args.iter().any(|arg| {
        [
            &b"-h"[..],
            b"--help",
            b"--help-long",
            b"--help-man",
            b"--version",
        ]
        .contains(arg)
    });
    if !is_query {
        return Plan::PassThrough;
    }
    /* Refused before the vault is asked for the token. */
    let given = |flag: &[u8]| {
        args.iter().any(|arg| {
            *arg == flag
                || arg
                    .strip_prefix(flag)
                    .is_some_and(|rest| rest.starts_with(b"="))
        })
    };
    if given(b"--server") {
        return Plan::Refuse(
            "--server is set by this wrapper from the vault item, the one Grafana the token is for"
                .into(),
        );
    }
    if given(b"--http.config.file") {
        return Plan::Refuse("--http.config.file is set by this wrapper to carry the token".into());
    }
    Plan::Query
}

/// A query's arguments, rewritten to reach Prometheus through the Grafana at
/// `address`, with the HTTP client config that carries the token at `config`.
#[must_use]
pub fn query(args: &[OsString], address: &str, config: &OsStr) -> Vec<OsString> {
    let proxy = format!("{address}{PROXY_PATH}");
    let mut config_flag = OsString::from("--http.config.file=");
    config_flag.push(config);
    let subcommand = args.get(1).cloned().unwrap_or_default();
    let server = if subcommand == "analyze" {
        format!("--server={proxy}")
    } else {
        proxy
    };
    [
        OsString::from("query"),
        config_flag,
        subcommand,
        OsString::from(server),
    ]
    .into_iter()
    .chain(args.iter().skip(2).cloned())
    .collect()
}

/// promtool's HTTP client config, sending `token` as a bearer credential
/// through the proxy the environment names.
#[must_use]
pub fn http_config(token: &str) -> String {
    /* Single-quoted for YAML, which escapes a quote by doubling it. */
    let token = token.replace('\'', "''");
    /* promtool's client ignores HTTPS_PROXY unless the config says to read
     * it. */
    format!(
        "authorization:\n  type: Bearer\n  credentials: '{token}'\nproxy_from_environment: true"
    )
}

/// A pipe holding `contents`, and the `/dev/fd` path a child reads it by.
/// The read end stays open across exec, so the program this process becomes
/// can read it; nothing touches disk, and no argv holds what it carries. Keep
/// the read end alive until the exec.
///
/// # Errors
///
/// When the pipe can't be made or written. Contents past the pipe's buffer
/// would block the write, which a config this small never reaches.
#[cfg(unix)]
pub fn readable_pipe(contents: &[u8]) -> std::io::Result<(std::io::PipeReader, OsString)> {
    use std::io::Write;
    use std::os::fd::AsRawFd;
    let (reader, mut writer) = std::io::pipe()?;
    writer.write_all(contents)?;
    drop(writer);
    let fd = reader.as_raw_fd();
    /* std opens pipes close-on-exec; clearing it is what lets the exec hand
     * the read end on. */
    // SAFETY: fcntl on a descriptor this function owns; it touches no memory.
    let cleared = unsafe {
        let flags = libc::fcntl(fd, libc::F_GETFD);
        flags >= 0 && libc::fcntl(fd, libc::F_SETFD, flags & !libc::FD_CLOEXEC) >= 0
    };
    if !cleared {
        return Err(std::io::Error::last_os_error());
    }
    Ok((reader, OsString::from(format!("/dev/fd/{fd}"))))
}

#[cfg(test)]
mod tests {
    use super::{Plan, http_config, plan, query};
    use std::ffi::{OsStr, OsString};

    fn args(values: &[&str]) -> Vec<OsString> {
        values.iter().map(OsString::from).collect()
    }

    #[test]
    fn every_query_subcommand_needs_the_token() {
        for subcommand in ["instant", "range", "series", "labels", "analyze"] {
            assert_eq!(
                plan(&args(&["query", subcommand, "up"])),
                Plan::Query,
                "{subcommand}"
            );
        }
    }

    #[test]
    fn local_commands_pass_through() {
        for form in [
            &["check", "rules", "x.yml"][..],
            &["tsdb", "list"],
            &[],
            &["query"],
            &["tsdb", "labels"],
        ] {
            assert_eq!(plan(&args(form)), Plan::PassThrough, "{form:?}");
        }
    }

    #[test]
    fn a_query_subcommand_after_a_flag_passes_through() {
        assert_eq!(
            plan(&args(&["--verbose", "query", "instant"])),
            Plan::PassThrough
        );
    }

    #[test]
    fn help_and_version_pass_through() {
        for flag in ["-h", "--help", "--help-long", "--help-man", "--version"] {
            assert_eq!(
                plan(&args(&["query", "instant", flag])),
                Plan::PassThrough,
                "{flag}"
            );
        }
    }

    #[test]
    fn a_query_refuses_a_server_or_a_config_in_either_form() {
        /* The token is for one Grafana, so nothing the caller passes may send
         * it elsewhere or replace the config that carries it. */
        for form in [
            &["query", "instant", "--server", "x"][..],
            &["query", "instant", "--server=x"],
            &["query", "range", "--http.config.file", "x"],
            &["query", "range", "--http.config.file=x"],
        ] {
            assert!(matches!(plan(&args(form)), Plan::Refuse(_)), "{form:?}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn refuses_a_server_that_is_not_utf8() {
        /* promtool reads it as a server all the same, so dropping it before
         * the check would send the token wherever it points. */
        use std::os::unix::ffi::OsStringExt;
        let server = OsString::from_vec(b"--server=https://elsewhere/\xff".to_vec());
        assert!(matches!(
            plan(&[OsString::from("query"), OsString::from("analyze"), server]),
            Plan::Refuse(_)
        ));
    }

    #[cfg(unix)]
    #[test]
    fn reads_the_subcommand_where_the_rewrite_does() {
        /* An argument that isn't UTF-8 ahead of the subcommand mustn't shift
         * which word the plan takes for it. */
        use std::os::unix::ffi::OsStringExt;
        let odd = OsString::from_vec(b"\xff".to_vec());
        assert_eq!(
            plan(&[odd, OsString::from("query"), OsString::from("instant")]),
            Plan::PassThrough
        );
    }

    #[test]
    fn passes_the_proxy_as_the_positional_server() {
        assert_eq!(
            query(
                &args(&["query", "instant", "up", "--time=1"]),
                "https://grafana.example",
                OsStr::new("/dev/fd/3")
            ),
            args(&[
                "query",
                "--http.config.file=/dev/fd/3",
                "instant",
                "https://grafana.example/api/datasources/proxy/uid/prometheus",
                "up",
                "--time=1",
            ])
        );
    }

    #[test]
    fn passes_the_proxy_to_analyze_as_a_flag() {
        assert_eq!(
            query(
                &args(&["query", "analyze", "--match=up"]),
                "https://grafana.example",
                OsStr::new("/dev/fd/3")
            ),
            args(&[
                "query",
                "--http.config.file=/dev/fd/3",
                "analyze",
                "--server=https://grafana.example/api/datasources/proxy/uid/prometheus",
                "--match=up",
            ])
        );
    }

    #[cfg(unix)]
    #[test]
    fn hands_a_child_the_pipe_by_its_path() {
        let (_reader, path) = super::readable_pipe(b"the config").unwrap();

        let output = std::process::Command::new("sh")
            .args(["-c", r#"cat "$1""#, "sh"])
            .arg(&path)
            .output()
            .unwrap();

        assert_eq!(output.stdout, b"the config");
    }

    #[test]
    fn sends_the_token_as_a_bearer_credential() {
        assert!(
            http_config("t0k").contains("authorization:\n  type: Bearer\n  credentials: 't0k'")
        );
    }

    #[test]
    fn doubles_a_quote_in_the_token_for_yaml() {
        assert!(http_config("a'b").contains("  credentials: 'a''b'"));
    }

    #[test]
    fn takes_the_proxy_from_the_environment() {
        assert!(
            http_config("t0k")
                .lines()
                .any(|line| line == "proxy_from_environment: true")
        );
    }
}
