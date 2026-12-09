//! Termux's `gt`: runs Gitea's CLI from its static linux-arm64 release, since
//! Termux packages no gt. That build can't resolve names through Android, so
//! the servers it's logged in to are resolved here and handed to it as a
//! hosts file; it needs Termux's CA bundle; and an SSH-signed login (`gt auth
//! login --ssh-agent-key`) needs the agent, which gt finds only through
//! `SSH_AUTH_SOCK`.

#[cfg(unix)]
fn main() {
    use dotfiles_termux::hosts::{host_of, hosts_bound};
    use dotfiles_termux::{exec, prefix, resolv_bound, ssh_agent_socket, ssl_cert_file};

    let prefix = prefix();
    let home = std::env::home_dir().unwrap_or_default();
    let program = home.join(".local/share/gitea-cli/gt");

    let config = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|dir| !dir.is_empty())
        .map_or_else(|| home.join(".config"), std::path::PathBuf::from)
        .join("gitea-cli/hosts.yml");
    let servers = dotfiles_gt::servers(&std::fs::read_to_string(config).unwrap_or_default());
    let hosts: Vec<&str> = servers
        .iter()
        .filter_map(|server| host_of(server))
        .collect();
    /* Termux's resolv.conf when nothing resolves, as before: it reaches
     * public servers, at least. */
    let mut gt = hosts_bound(&prefix, &program, "gt", &hosts)
        .ok()
        .flatten()
        .unwrap_or_else(|| resolv_bound(&prefix, &program));
    gt.args(std::env::args_os().skip(1)).env(
        "SSL_CERT_FILE",
        ssl_cert_file(std::env::var_os("SSL_CERT_FILE"), &prefix),
    );
    if let Some(socket) = ssh_agent_socket(&prefix) {
        gt.env("SSH_AUTH_SOCK", socket);
    }

    exec(&mut gt, "gt");
}

#[cfg(not(unix))]
fn main() {
    eprintln!("gt: this wrapper runs on Termux only");
    std::process::exit(1);
}
