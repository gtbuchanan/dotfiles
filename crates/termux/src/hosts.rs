//! Names for static Linux builds, resolved the way the rest of Termux
//! resolves them.
//!
//! Native tools call bionic's `getaddrinfo`, which asks Android's resolver
//! and so the DNS the network hands out. A static Go build reads
//! `/etc/resolv.conf` instead, which Android doesn't have, and falls back to
//! `localhost:53`. So a wrapper resolves the hosts a run will reach itself,
//! through the standard library and so through bionic, and hands the build a
//! hosts file under proot. Go reads `/etc/hosts` before DNS, and TLS still
//! sees the real name.

use std::net::IpAddr;
#[cfg(unix)]
use std::path::Path;

/// The host in `url`: no scheme, credentials, port, path, query or fragment.
#[must_use]
pub fn host_of(url: &str) -> Option<&str> {
    let (_, rest) = url.split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let authority = authority.rsplit('@').next().unwrap_or_default();
    let host = match authority.strip_prefix('[') {
        Some(bracketed) => bracketed.split(']').next().unwrap_or_default(),
        None => authority.split(':').next().unwrap_or_default(),
    };
    (!host.is_empty()).then_some(host)
}

/// A hosts file holding `entries`, after the loopback names every hosts file
/// carries.
#[must_use]
pub fn hosts_file(entries: &[(IpAddr, String)]) -> String {
    std::iter::once("127.0.0.1 localhost\n::1 localhost\n".to_owned())
        .chain(
            entries
                .iter()
                .map(|(address, name)| format!("{address} {name}\n")),
        )
        .collect()
}

/// Every address `hosts` resolve to through Android's resolver, each paired
/// with its name once, in the order resolved. A host that doesn't resolve is
/// left out.
#[must_use]
pub fn resolve(hosts: &[&str]) -> Vec<(IpAddr, String)> {
    use std::net::ToSocketAddrs;
    hosts
        .iter()
        .flat_map(|host| {
            (*host, 0)
                .to_socket_addrs()
                .into_iter()
                .flatten()
                .map(move |address| (address.ip(), (*host).to_owned()))
        })
        .fold(Vec::new(), |mut entries, entry| {
            if !entries.contains(&entry) {
                entries.push(entry);
            }
            entries
        })
}

/// `program` under proot with a hosts file mapping `hosts` to the addresses
/// Android resolves for them, and Termux's resolv.conf for any other name it
/// reaches, or `None` when none resolves or proot isn't installed, so the
/// caller can fall back. The file is `name` under `$TMPDIR/dotfiles-hosts`, replaced on
/// each run rather than left behind: the program this process execs into
/// still has to read it.
///
/// # Errors
///
/// When the hosts file can't be written.
#[cfg(unix)]
pub fn hosts_bound(
    prefix: &Path,
    program: &Path,
    name: &str,
    hosts: &[&str],
) -> std::io::Result<Option<std::process::Command>> {
    hosts_bound_in(
        &std::env::temp_dir().join("dotfiles-hosts"),
        prefix,
        program,
        name,
        hosts,
    )
}

/// `program` with `hosts` resolved through Android as [`hosts_bound`] does,
/// or `program` alone when none resolves or the hosts file can't be written:
/// a run that would fail to resolve fails no worse for trying.
#[cfg(unix)]
#[must_use]
pub fn launch(prefix: &Path, program: &Path, name: &str, hosts: &[&str]) -> std::process::Command {
    launch_in(
        &std::env::temp_dir().join("dotfiles-hosts"),
        prefix,
        program,
        name,
        hosts,
    )
}

/// `program` with `hosts` resolved through Android as [`hosts_bound`] does,
/// or under proot with only Termux's resolv.conf when that can't be had: a
/// static Go build that reaches more than the hosts it names needs a resolver
/// either way, and the public DNS there reaches public names at least.
#[cfg(unix)]
#[must_use]
pub fn hosts_or_resolv_bound(
    prefix: &Path,
    program: &Path,
    name: &str,
    hosts: &[&str],
) -> std::process::Command {
    hosts_bound(prefix, program, name, hosts)
        .ok()
        .flatten()
        .unwrap_or_else(|| crate::resolv_bound(prefix, program))
}

/// [`launch`] with the hosts file in `dir`.
#[cfg(unix)]
#[must_use]
pub fn launch_in(
    dir: &Path,
    prefix: &Path,
    program: &Path,
    name: &str,
    hosts: &[&str],
) -> std::process::Command {
    hosts_bound_in(dir, prefix, program, name, hosts)
        .ok()
        .flatten()
        .unwrap_or_else(|| std::process::Command::new(program))
}

/// [`hosts_bound`] with the hosts file in `dir`.
///
/// # Errors
///
/// When the hosts file can't be written.
#[cfg(unix)]
pub fn hosts_bound_in(
    dir: &Path,
    prefix: &Path,
    program: &Path,
    name: &str,
    hosts: &[&str],
) -> std::io::Result<Option<std::process::Command>> {
    let proot = crate::bin(prefix, "proot");
    let entries = resolve(hosts);
    if !crate::is_executable(&proot) || entries.is_empty() {
        return Ok(None);
    }
    /* Renamed into place, so a run already reading the file never sees it
     * half-written. */
    std::fs::create_dir_all(dir)?;
    let file = dir.join(name);
    let temporary = dir.join(format!("{name}.{}.tmp", std::process::id()));
    let written = std::fs::write(&temporary, hosts_file(&entries))
        .and_then(|()| std::fs::rename(&temporary, &file));
    if let Err(error) = written {
        let _ = std::fs::remove_file(&temporary);
        return Err(error);
    }

    let mut hosts_binding = file.into_os_string();
    hosts_binding.push(":/etc/hosts");
    let mut resolv_binding = prefix.join("etc/resolv.conf").into_os_string();
    resolv_binding.push(":/etc/resolv.conf");
    let mut command = std::process::Command::new(proot);
    command
        .arg("-b")
        .arg(hosts_binding)
        .arg("-b")
        .arg(resolv_binding)
        .arg(program);
    Ok(Some(command))
}

#[cfg(test)]
mod tests {
    use super::{host_of, hosts_file, resolve};
    use std::net::IpAddr;

    #[test]
    fn takes_the_host_from_a_url() {
        for url in [
            "https://grafana.example",
            "https://grafana.example/",
            "https://grafana.example:8443/api",
            "https://user:pass@grafana.example/x",
            "http://grafana.example",
            "https://grafana.example?orgId=1",
            "https://grafana.example#top",
        ] {
            assert_eq!(host_of(url), Some("grafana.example"), "{url}");
        }
    }

    #[test]
    fn takes_a_bracketed_ipv6_host_without_its_port() {
        assert_eq!(host_of("https://[2001:db8::7]:8443/x"), Some("2001:db8::7"));
    }

    #[test]
    fn has_no_host_without_a_scheme() {
        assert_eq!(host_of("grafana.example"), None);
    }

    #[test]
    fn has_no_host_for_an_empty_authority() {
        assert_eq!(host_of("https:///path"), None);
    }

    #[test]
    fn writes_each_entry_after_the_loopback_names() {
        let entries = [
            (
                "192.0.2.7".parse::<IpAddr>().unwrap(),
                "grafana.example".to_owned(),
            ),
            (
                "2001:db8::7".parse::<IpAddr>().unwrap(),
                "grafana.example".to_owned(),
            ),
        ];
        assert_eq!(
            hosts_file(&entries),
            "127.0.0.1 localhost\n::1 localhost\n192.0.2.7 grafana.example\n2001:db8::7 grafana.example\n"
        );
    }

    #[test]
    fn resolves_a_name_android_knows() {
        let resolved = resolve(&["localhost"]);
        assert!(
            resolved
                .iter()
                .any(|(address, name)| address.is_loopback() && name == "localhost"),
            "{resolved:?}"
        );
    }

    #[test]
    fn resolves_a_host_listed_twice_once() {
        /* Another name between the two, so the repeat isn't adjacent. */
        let resolved = resolve(&["localhost", "127.0.0.1", "localhost"]);
        let mut distinct = resolved.clone();
        distinct.sort();
        distinct.dedup();
        assert_eq!(resolved.len(), distinct.len(), "{resolved:?}");
    }

    #[test]
    fn leaves_out_a_name_that_does_not_resolve() {
        assert_eq!(resolve(&["no-such-host.invalid"]), []);
    }

    /* A sandbox holding a Termux prefix with a proot in it, and the directory
     * the hosts file goes in. */
    #[cfg(unix)]
    struct Fixture {
        sandbox: dotfiles_test_utils::Sandbox,
    }

    #[cfg(unix)]
    impl Fixture {
        fn new() -> Self {
            let sandbox = dotfiles_test_utils::Sandbox::new();
            sandbox.stub("prefix/bin/proot", "exit 0\n");
            Self { sandbox }
        }

        fn prefix(&self) -> std::path::PathBuf {
            self.sandbox.root().join("prefix")
        }

        fn dir(&self) -> std::path::PathBuf {
            self.sandbox.root().join("hosts")
        }

        fn bound(&self, hosts: &[&str]) -> std::io::Result<Option<std::process::Command>> {
            super::hosts_bound_in(
                &self.dir(),
                &self.prefix(),
                std::path::Path::new("/shims/gt"),
                "gt",
                hosts,
            )
        }
    }

    #[cfg(unix)]
    #[test]
    fn binds_the_hosts_file_and_termux_resolv_conf() {
        /* The hosts file answers for the hosts listed, and Termux's
         * resolv.conf for any other name the program reaches. */
        let fixture = Fixture::new();

        let command = fixture.bound(&["localhost"]).unwrap().unwrap();

        assert_eq!(command.get_program(), fixture.prefix().join("bin/proot"));
        let hosts = format!("{}:/etc/hosts", fixture.dir().join("gt").display());
        let resolv = format!(
            "{}:/etc/resolv.conf",
            fixture.prefix().join("etc/resolv.conf").display()
        );
        assert_eq!(
            command.get_args().collect::<Vec<_>>(),
            ["-b", hosts.as_str(), "-b", resolv.as_str(), "/shims/gt"]
        );
    }

    #[cfg(unix)]
    #[test]
    fn writes_the_resolved_addresses_after_the_loopback_names() {
        let fixture = Fixture::new();

        let _ = fixture.bound(&["localhost"]);

        let written = fixture.sandbox.read("hosts/gt").unwrap_or_default();
        let lines: Vec<&str> = written.lines().collect();
        assert_eq!(lines[..2], ["127.0.0.1 localhost", "::1 localhost"]);
        assert!(lines.len() > 2, "{written}");
        assert!(
            lines[2..]
                .iter()
                .all(|line| ["127.0.0.1 localhost", "::1 localhost"].contains(line)),
            "{written}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn falls_back_when_no_host_resolves() {
        let fixture = Fixture::new();
        assert!(fixture.bound(&["no-such-host.invalid"]).unwrap().is_none());
    }

    #[cfg(unix)]
    #[test]
    fn falls_back_without_proot() {
        /* Only some install scripts install proot, so a host without it runs
         * the program as before rather than failing to start it. */
        let sandbox = dotfiles_test_utils::Sandbox::new();
        let command = super::hosts_bound_in(
            &sandbox.root().join("hosts"),
            &sandbox.root().join("prefix"),
            std::path::Path::new("/shims/gt"),
            "gt",
            &["localhost"],
        )
        .unwrap();
        assert!(command.is_none());
    }

    #[cfg(unix)]
    #[test]
    fn falls_back_when_proot_is_not_executable() {
        let sandbox = dotfiles_test_utils::Sandbox::new();
        let proot = sandbox.root().join("prefix/bin/proot");
        std::fs::create_dir_all(proot.parent().unwrap()).unwrap();
        std::fs::write(&proot, "").unwrap();
        let command = super::hosts_bound_in(
            &sandbox.root().join("hosts"),
            &sandbox.root().join("prefix"),
            std::path::Path::new("/shims/gt"),
            "gt",
            &["localhost"],
        )
        .unwrap();
        assert!(command.is_none());
    }

    #[cfg(unix)]
    #[test]
    fn leaves_no_temporary_file_when_the_rename_fails() {
        let fixture = Fixture::new();
        std::fs::create_dir_all(fixture.dir().join("gt/occupied")).unwrap();

        assert!(fixture.bound(&["localhost"]).is_err());

        let left: Vec<_> = std::fs::read_dir(fixture.dir())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(left, ["gt"]);
    }

    #[cfg(unix)]
    #[test]
    fn launches_a_resolved_host_under_proot() {
        let fixture = Fixture::new();
        let command = super::launch_in(
            &fixture.dir(),
            &fixture.prefix(),
            std::path::Path::new("/shims/logcli"),
            "logcli",
            &["localhost"],
        );
        assert_eq!(command.get_program(), fixture.prefix().join("bin/proot"));
    }

    #[cfg(unix)]
    #[test]
    fn launches_the_program_alone_when_nothing_resolves() {
        let fixture = Fixture::new();
        let command = super::launch_in(
            &fixture.dir(),
            &fixture.prefix(),
            std::path::Path::new("/shims/logcli"),
            "logcli",
            &["no-such-host.invalid"],
        );
        assert_eq!(
            (command.get_program(), command.get_args().count()),
            (std::ffi::OsStr::new("/shims/logcli"), 0)
        );
    }
}
