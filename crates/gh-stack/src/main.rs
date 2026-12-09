//! Termux's `gh stack`: runs gh-stack's static linux-arm64 release, the only
//! arm64 build it publishes. The release sits beside this launcher in gh's
//! extension directory. It can't resolve names through Android, so the
//! servers gh is logged in to are resolved here and handed to it as a hosts
//! file, and it looks for CA roots at the standard paths, so it gets
//! Termux's bundle.

#[cfg(unix)]
fn main() {
    use dotfiles_termux::hosts::hosts_or_resolv_bound;
    use dotfiles_termux::{exec, prefix, ssl_cert_file};
    use std::path::PathBuf;

    let prefix = prefix();
    let Ok(launcher) = std::env::current_exe() else {
        eprintln!("gh-stack: can't find the extension directory this launcher runs from");
        std::process::exit(127);
    };
    let release = launcher.with_file_name("gh-stack-linux-arm64");

    /* Where gh itself looks. */
    let nonempty = |name| std::env::var_os(name).filter(|value| !value.is_empty());
    let config = nonempty("GH_CONFIG_DIR")
        .map(PathBuf::from)
        .or_else(|| nonempty("XDG_CONFIG_HOME").map(|dir| PathBuf::from(dir).join("gh")))
        .or_else(|| std::env::home_dir().map(|home| home.join(".config/gh")))
        .map(|dir| dir.join("hosts.yml"));
    let hosts = dotfiles_gh_stack::hosts(
        &config
            .and_then(|config| std::fs::read_to_string(config).ok())
            .unwrap_or_default(),
    );
    let hosts: Vec<&str> = hosts.iter().map(String::as_str).collect();

    let mut gh_stack = hosts_or_resolv_bound(&prefix, &release, "gh-stack", &hosts);
    gh_stack.args(std::env::args_os().skip(1)).env(
        "SSL_CERT_FILE",
        ssl_cert_file(std::env::var_os("SSL_CERT_FILE"), &prefix),
    );

    exec(&mut gh_stack, "gh-stack");
}

#[cfg(not(unix))]
fn main() {
    eprintln!("gh-stack: this launcher runs on Termux only");
    std::process::exit(1);
}
