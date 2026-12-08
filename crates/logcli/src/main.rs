//! Termux's `logcli`: runs logcli against the homelab's Loki, with a Grafana
//! service-account token in its environment and nowhere else.
//!
//! Loki is read through Grafana's data source proxy, which takes a Viewer
//! token as a bearer credential. The vault's `grafana` profile resolves the
//! address and the token; PATH puts ~/.local/bin/wrappers ahead of mise's
//! shims, so agents, scripts and shells all reach this rather than the binary.
//! Help and version never reach Loki, so they skip the vault and never raise a
//! prompt on a cold cache.

#[cfg(unix)]
fn main() {
    use dotfiles_logcli::{Plan, environment, plan};
    use std::process::Command;

    let die = |message: &str| -> ! {
        eprintln!("logcli: {message}");
        std::process::exit(1);
    };
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let home = std::env::home_dir().unwrap_or_default();
    let Some(shim) = dotfiles_termux::mise_shim(&home, "logcli") else {
        eprintln!("logcli: mise shim not found; run 'mise install' to install the pinned CLI");
        std::process::exit(127);
    };
    let plan = plan(&args);
    if let Plan::Refuse(reason) = &plan {
        die(reason);
    }

    /* The stock Go build looks for CA roots under /etc, where Android keeps
     * none. */
    let prefix = dotfiles_termux::prefix();
    let mut logcli = Command::new(shim);
    logcli.args(&args).env(
        "SSL_CERT_FILE",
        dotfiles_termux::ssl_cert_file(std::env::var_os("SSL_CERT_FILE"), &prefix),
    );
    if plan == Plan::Query {
        match dotfiles_vault::system::credential("grafana") {
            Ok(credential) => {
                logcli.envs(environment(&credential.address, &credential.token));
            }
            Err(problem) => die(&format!("{problem}; run 'vault grafana check'")),
        }
    }
    /* exec, so nothing outlives logcli holding the token. */
    dotfiles_termux::exec(&mut logcli, "logcli");
}

#[cfg(not(unix))]
fn main() {
    eprintln!("logcli: this wrapper runs on Termux only");
    std::process::exit(1);
}
