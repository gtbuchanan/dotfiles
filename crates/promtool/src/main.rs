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
    use dotfiles_termux::{installed_home, installed_shim};
    use std::process::Command;

    let die = |message: &str| -> ! { dotfiles_termux::fail("promtool", message) };
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let home = installed_home("promtool", "promtool");
    let shim = installed_shim(&home, "promtool");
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

    /* The stock Go build can't resolve names through Android, or find CA
     * roots under /etc, where Android keeps none. The proxy script handles
     * both. */
    let mut promtool = dotfiles_termux::proxied(&home, "promtool");
    dotfiles_termux::exec(
        promtool.args(query(&args, &credential.address, &config_path)),
        "promtool",
    );
}

#[cfg(not(unix))]
fn main() {
    eprintln!("promtool: this wrapper runs on Termux only");
    std::process::exit(1);
}
