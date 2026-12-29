//! What every Termux wrapper does around the command it wraps: find Termux's
//! prefix and the program it wraps, end itself when either is missing or a
//! step fails, and hand the process over to the wrapped command. Also what a static Linux build needs to run
//! here, where Android has no `/etc/resolv.conf` or standard CA paths, and the
//! ssh-agent Termux starts only inside its own wrappers.

pub mod dialog;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitStatus;

/// Where Termux installs itself when nothing names the prefix.
pub const DEFAULT_PREFIX: &str = "/data/data/com.termux/files/usr";

/// Termux's prefix from `TERMUX__PREFIX`, then `PREFIX`, skipping an empty
/// one as `${TERMUX__PREFIX:-$PREFIX}` does.
#[must_use]
pub fn prefix_from(termux_prefix: Option<OsString>, prefix: Option<OsString>) -> PathBuf {
    [termux_prefix, prefix]
        .into_iter()
        .flatten()
        .find(|value| !value.is_empty())
        .map_or_else(|| PathBuf::from(DEFAULT_PREFIX), PathBuf::from)
}

/// Termux's prefix from the environment.
#[must_use]
pub fn prefix() -> PathBuf {
    prefix_from(
        std::env::var_os("TERMUX__PREFIX"),
        std::env::var_os("PREFIX"),
    )
}

/// The environment variable `name`, with an empty one read as unset, as a
/// shell's `${name:-...}` reads it.
#[must_use]
pub fn var(name: &str) -> Option<OsString> {
    std::env::var_os(name).filter(|value| !value.is_empty())
}

/// The XDG config directory: `xdg` from `XDG_CONFIG_HOME` when it names one,
/// else `.config` under `home`.
#[must_use]
pub fn config_home(xdg: Option<OsString>, home: Option<&Path>) -> Option<PathBuf> {
    xdg.filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
        .or_else(|| home.map(|home| home.join(".config")))
}

/// The executable `name` in the prefix's `bin`.
#[must_use]
pub fn bin(prefix: &Path, name: &str) -> PathBuf {
    prefix.join("bin").join(name)
}

/// mise's shim for `tool` under `home`, when it's installed and executable.
/// A wrapper that outranks the shim on PATH runs the tool through it.
#[cfg(unix)]
#[must_use]
pub fn mise_shim(home: &Path, tool: &str) -> Option<PathBuf> {
    let shim = home.join(".local/share/mise/shims").join(tool);
    is_executable(&shim).then_some(shim)
}

/// Whether `path` is a file someone may execute.
#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path)
        .is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
}

/// The CA bundle for `SSL_CERT_FILE`: the caller's when set, else Termux's.
/// Static Linux builds look for roots at the standard paths, which Android
/// doesn't have.
#[cfg(unix)]
#[must_use]
fn ssl_cert_file(current: Option<OsString>, prefix: &Path) -> OsString {
    current
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| prefix.join("etc/tls/cert.pem").into_os_string())
}

/// `command` with the CA bundle `ssl_cert_file` picks for it from this
/// process's environment.
#[cfg(unix)]
pub fn with_ssl_cert_file<'a>(
    command: &'a mut std::process::Command,
    prefix: &Path,
) -> &'a mut std::process::Command {
    command.env(
        "SSL_CERT_FILE",
        ssl_cert_file(std::env::var_os("SSL_CERT_FILE"), prefix),
    )
}

/// `tool` run through `~/.local/lib/termux-proxy-exec` under `home`, which
/// points it at the local proxy and Termux's CA bundle: a static Linux build
/// can't resolve names on Android, and the proxy resolves them for it.
#[cfg(unix)]
#[must_use]
pub fn proxied(home: &Path, tool: &str) -> std::process::Command {
    let mut command = std::process::Command::new(home.join(".local/lib/termux-proxy-exec"));
    command.arg(tool);
    command
}

/// The ssh-agent socket after Termux's `source-ssh-agent.sh` has started and
/// seeded the agent, or `None` when the script can't run. The script is
/// sourced rather than reimplemented, so Termux's `start_agent.sh` override
/// keeps deciding how the agent is seeded.
#[cfg(unix)]
#[must_use]
pub fn ssh_agent_socket(prefix: &Path) -> Option<OsString> {
    /* Only the printf writes to the captured stdout; the script's own prompts
     * and messages keep the caller's stdin and stderr. */
    let output = std::process::Command::new("sh")
        .args(["-c", r#". "$1" && printf %s "$SSH_AUTH_SOCK""#, "sh"])
        .arg(prefix.join("libexec/source-ssh-agent.sh"))
        .stdin(std::process::Stdio::inherit())
        .stderr(std::process::Stdio::inherit())
        .output()
        .ok()?;
    (!output.stdout.is_empty()).then(|| bytes_to_os_string(output.stdout))
}

#[cfg(unix)]
fn bytes_to_os_string(bytes: Vec<u8>) -> OsString {
    use std::os::unix::ffi::OsStringExt;
    OsString::from_vec(bytes)
}

/// The exit code a shell would report for a child that ended with `status`:
/// its own code, or 128 plus the signal that ended it.
#[must_use]
pub fn exit_code(status: ExitStatus) -> i32 {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(signal) = status.signal() {
            return 128 + signal;
        }
    }
    status.code().unwrap_or(1)
}

/// Runs `command`, ending this process the way a shell's `command || exit`
/// would when it fails: with its exit code, or 127 when it can't start.
pub fn run_or_exit(command: &mut std::process::Command, name: &str) {
    match command.status() {
        Ok(status) if status.success() => {}
        Ok(status) => std::process::exit(exit_code(status)),
        Err(error) => {
            eprintln!("{name}: {error}");
            std::process::exit(127);
        }
    }
}

/// Ends this wrapper with `message`, as a failure of its own rather than of
/// the command it wraps.
pub fn fail(name: &str, message: &str) -> ! {
    eprintln!("{name}: {message}");
    std::process::exit(1);
}

/// The home directory `program` is installed under, or the end of this
/// wrapper, with 127 as a shell reports a command it can't find.
#[must_use]
pub fn installed_home(name: &str, program: &str) -> PathBuf {
    std::env::home_dir().unwrap_or_else(|| {
        eprintln!("{name}: can't find the home directory {program} is installed under");
        std::process::exit(127);
    })
}

/// mise's shim for `tool` under `home`, or the end of this wrapper, with 127
/// as a shell reports a command it can't find.
#[cfg(unix)]
#[must_use]
pub fn installed_shim(home: &Path, tool: &str) -> PathBuf {
    mise_shim(home, tool).unwrap_or_else(|| {
        eprintln!("{tool}: mise shim not found; run 'mise install' to install the pinned CLI");
        std::process::exit(127);
    })
}

/// Replaces this process with `command`, as a shell's `exec` does. Returns
/// only by exiting, with 127 when the command isn't found and 126 otherwise.
#[cfg(unix)]
pub fn exec(command: &mut std::process::Command, name: &str) -> ! {
    use std::os::unix::process::CommandExt;
    let error = command.exec();
    eprintln!("{name}: {error}");
    std::process::exit(if error.kind() == std::io::ErrorKind::NotFound {
        127
    } else {
        126
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_termux_prefix() {
        assert_eq!(
            prefix_from(Some("/termux".into()), Some("/plain".into())),
            PathBuf::from("/termux"),
        );
    }

    #[test]
    fn falls_back_to_prefix() {
        assert_eq!(
            prefix_from(None, Some("/plain".into())),
            PathBuf::from("/plain")
        );
    }

    #[test]
    fn falls_back_to_termux_default_path() {
        assert_eq!(prefix_from(None, None), PathBuf::from(DEFAULT_PREFIX));
    }

    #[test]
    fn skips_an_empty_termux_prefix() {
        assert_eq!(
            prefix_from(Some("".into()), Some("/plain".into())),
            PathBuf::from("/plain"),
        );
    }

    #[test]
    fn prefers_the_xdg_config_home() {
        assert_eq!(
            config_home(Some("/xdg".into()), Some(Path::new("/home"))),
            Some(PathBuf::from("/xdg")),
        );
    }

    #[test]
    fn falls_back_to_the_config_directory_under_home() {
        assert_eq!(
            config_home(None, Some(Path::new("/home"))),
            Some(PathBuf::from("/home/.config")),
        );
    }

    #[test]
    fn skips_an_empty_xdg_config_home() {
        assert_eq!(
            config_home(Some("".into()), Some(Path::new("/home"))),
            Some(PathBuf::from("/home/.config")),
        );
    }

    #[test]
    fn keeps_the_xdg_config_home_without_a_home() {
        assert_eq!(
            config_home(Some("/xdg".into()), None),
            Some(PathBuf::from("/xdg")),
        );
    }

    #[test]
    fn has_no_config_home_without_either() {
        assert_eq!(config_home(None, None), None);
    }

    #[test]
    fn names_an_executable_in_the_prefix_bin() {
        assert_eq!(
            bin(&PathBuf::from("/termux"), "docker"),
            PathBuf::from("/termux/bin/docker"),
        );
    }

    #[cfg(unix)]
    #[test]
    fn finds_an_installed_mise_shim() {
        let sandbox = gtbuchanan_test_utils::Sandbox::new();
        sandbox.stub("home/.local/share/mise/shims/logcli", "exit 0\n");
        assert_eq!(
            mise_shim(&sandbox.root().join("home"), "logcli"),
            Some(sandbox.root().join("home/.local/share/mise/shims/logcli"))
        );
    }

    #[cfg(unix)]
    #[test]
    fn has_no_shim_for_a_tool_mise_has_not_installed() {
        let sandbox = gtbuchanan_test_utils::Sandbox::new();
        assert_eq!(mise_shim(&sandbox.root().join("home"), "logcli"), None);
    }

    #[cfg(unix)]
    #[test]
    fn has_no_shim_that_is_not_executable() {
        let sandbox = gtbuchanan_test_utils::Sandbox::new();
        let shim = sandbox.root().join("home/.local/share/mise/shims/logcli");
        std::fs::create_dir_all(shim.parent().unwrap()).unwrap();
        std::fs::write(&shim, "").unwrap();
        assert_eq!(mise_shim(&sandbox.root().join("home"), "logcli"), None);
    }

    #[cfg(unix)]
    #[test]
    fn runs_a_tool_through_the_proxy_script() {
        let sandbox = gtbuchanan_test_utils::Sandbox::new();
        let _ = sandbox.recording_stub("home/.local/lib/termux-proxy-exec", "exit 0\n");

        let _ = sandbox.output(proxied(&sandbox.root().join("home"), "logcli").arg("query"));

        assert_eq!(
            sandbox.recorded_args("home/.local/lib/termux-proxy-exec"),
            Some(vec!["logcli".into(), "query".into()])
        );
    }

    #[cfg(unix)]
    #[test]
    fn keeps_the_callers_ssl_cert_file() {
        assert_eq!(
            ssl_cert_file(Some("/custom/ca.pem".into()), Path::new("/termux")),
            OsString::from("/custom/ca.pem"),
        );
    }

    #[cfg(unix)]
    #[test]
    fn defaults_ssl_cert_file_to_the_termux_bundle() {
        assert_eq!(
            ssl_cert_file(None, Path::new("/termux")),
            OsString::from("/termux/etc/tls/cert.pem"),
        );
    }

    #[cfg(unix)]
    #[test]
    fn replaces_an_empty_ssl_cert_file() {
        assert_eq!(
            ssl_cert_file(Some("".into()), Path::new("/termux")),
            OsString::from("/termux/etc/tls/cert.pem"),
        );
    }

    #[cfg(unix)]
    #[test]
    fn reads_the_socket_the_agent_script_exports() {
        let sandbox = gtbuchanan_test_utils::Sandbox::new();
        let script = sandbox.root().join("prefix/libexec/source-ssh-agent.sh");
        std::fs::create_dir_all(script.parent().unwrap()).unwrap();
        std::fs::write(&script, "export SSH_AUTH_SOCK=/run/agent.socket\n").unwrap();

        assert_eq!(
            sandbox.spawning(|| ssh_agent_socket(&sandbox.root().join("prefix"))),
            Some(OsString::from("/run/agent.socket")),
        );
    }

    #[cfg(unix)]
    #[test]
    fn has_no_socket_without_the_agent_script() {
        let sandbox = gtbuchanan_test_utils::Sandbox::new();
        assert_eq!(
            sandbox.spawning(|| ssh_agent_socket(&sandbox.root().join("prefix"))),
            None
        );
    }

    /* Spawned under the sandbox's lock, as every fork in this binary is: a
     * fork that lands while another test copies in a stub holds that stub
     * open for writing, and its exec fails with ETXTBSY. */
    #[cfg(unix)]
    fn sh(script: &str) -> ExitStatus {
        gtbuchanan_test_utils::Sandbox::new().spawning(|| {
            std::process::Command::new("sh")
                .args(["-c", script])
                .status()
                .unwrap()
        })
    }

    #[cfg(unix)]
    #[test]
    fn reports_the_code_a_child_exited_with() {
        assert_eq!(exit_code(sh("exit 3")), 3);
    }

    #[cfg(unix)]
    #[test]
    fn reports_zero_for_a_child_that_succeeded() {
        assert_eq!(exit_code(sh("exit 0")), 0);
    }

    // A shell reports 128 plus the signal for a child a signal ended.
    #[cfg(unix)]
    #[test]
    fn reports_128_plus_the_signal_that_ended_a_child() {
        assert_eq!(exit_code(sh("kill -TERM $$")), 128 + 15);
    }
}
