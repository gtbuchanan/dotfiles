//! Termux's `gt`: runs Gitea's CLI from its static linux-arm64 release, since
//! Termux packages no gt. That build can't resolve names through Android, so
//! the servers it's logged in to are resolved here and handed to it as a
//! hosts file; it needs Termux's CA bundle; and an SSH-signed login (`gt auth
//! login --ssh-agent-key`) needs the agent, which gt finds only through
//! `SSH_AUTH_SOCK`.

#[cfg(unix)]
fn main() {
    use dotfiles_termux::hosts::{host_of, hosts_or_resolv_bound};
    use dotfiles_termux::{
        config_home, exec, installed_home, prefix, ssh_agent_socket, var, with_ssl_cert_file,
    };

    let prefix = prefix();
    let home = installed_home("gt", "gt");
    let program = home.join(".local/share/gitea-cli/release/gt");

    let config = config_home(var("XDG_CONFIG_HOME"), Some(&home))
        .map(|dir| dir.join("gitea-cli/hosts.yml"))
        .and_then(|config| std::fs::read_to_string(config).ok());
    let servers = dotfiles_gt::servers(&config.unwrap_or_default());
    let hosts: Vec<&str> = servers
        .iter()
        .filter_map(|server| host_of(server))
        .collect();
    let mut gt = hosts_or_resolv_bound(&prefix, &program, "gt", &hosts);
    with_ssl_cert_file(gt.args(std::env::args_os().skip(1)), &prefix);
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
