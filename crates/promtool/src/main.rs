//! Termux's `promtool`: runs promtool's queries against the homelab's
//! Prometheus, with a Grafana service-account token handed to promtool alone.
//!
//! Prometheus is read through Grafana's data source proxy, which takes a
//! Viewer token as a bearer credential. The vault's `grafana` profile resolves
//! the address and the token, the same ones logcli uses, so a warm cache
//! serves both. The token reaches promtool in an HTTP client config on a pipe
//! it inherits, never in argv or on disk.

#[cfg(unix)]
fn main() {
    use dotfiles_promtool::{Plan, http_config, plan, query, readable_pipe};
    use std::process::Command;

    let die = |message: &str| -> ! {
        eprintln!("promtool: {message}");
        std::process::exit(1);
    };
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let Some(home) = std::env::home_dir() else {
        eprintln!("promtool: can't find the home directory promtool is installed under");
        std::process::exit(127);
    };
    let Some(shim) = dotfiles_termux::mise_shim(&home, "promtool") else {
        eprintln!("promtool: mise shim not found; run 'mise install' to install the pinned CLI");
        std::process::exit(127);
    };
    match plan(&args) {
        Plan::PassThrough => {
            dotfiles_termux::exec(Command::new(&shim).args(&args), "promtool");
        }
        Plan::Refuse(reason) => die(&reason),
        Plan::Query => {}
    }

    let credential = dotfiles_vault::system::credential("grafana")
        .unwrap_or_else(|problem| die(&format!("{problem}; run 'vault grafana check'")));
    let (_config, config_path) = readable_pipe(http_config(&credential.token).as_bytes())
        .unwrap_or_else(|error| die(&format!("could not pass the token to promtool: {error}")));

    /* The stock Go build can't resolve through Android, so Grafana's host is
     * resolved here and handed to it, and it looks for CA roots under /etc,
     * where Android keeps none. */
    let prefix = dotfiles_termux::prefix();
    let host = dotfiles_termux::hosts::host_of(&credential.address);
    let mut promtool = dotfiles_termux::hosts::launch(&prefix, &shim, "promtool", host.as_slice());
    promtool
        .args(query(&args, &credential.address, &config_path))
        .env(
            "SSL_CERT_FILE",
            dotfiles_termux::ssl_cert_file(std::env::var_os("SSL_CERT_FILE"), &prefix),
        );
    dotfiles_termux::exec(&mut promtool, "promtool");
}

#[cfg(not(unix))]
fn main() {
    eprintln!("promtool: this wrapper runs on Termux only");
    std::process::exit(1);
}
