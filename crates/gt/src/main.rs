//! Termux's `gt`: runs Gitea's CLI from its static linux-arm64 release, since
//! Termux packages no gt. That build needs proot's `resolv.conf` bind and
//! Termux's CA bundle, and an SSH-signed login (`gt auth login
//! --ssh-agent-key`) needs the agent, which gt finds only through
//! `SSH_AUTH_SOCK`.

#[cfg(unix)]
fn main() {
    use dotfiles_termux::{exec, prefix, resolv_bound, ssh_agent_socket, ssl_cert_file};

    let prefix = prefix();
    let home = std::env::home_dir().unwrap_or_default();

    let mut gt = resolv_bound(&prefix, &home.join(".local/share/gitea-cli/gt"));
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
