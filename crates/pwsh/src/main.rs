//! Termux's `pwsh`: runs PowerShell's glibc linux-arm64 build, since
//! Microsoft ships none for bionic. The Termux DSC document installs the
//! pinned release into `release` and patches the binary to glibc-runner's
//! loader.

#[cfg(unix)]
fn main() {
    use std::io::IsTerminal;

    let prefix = dotfiles_termux::prefix();
    let home = dotfiles_termux::installed_home("pwsh", "PowerShell");
    let binary = home.join(".local/share/powershell/release/pwsh");
    let tmp =
        dotfiles_termux::var("TMPDIR").map_or_else(|| prefix.join("tmp"), std::path::PathBuf::from);
    let args: Vec<_> = std::env::args_os().skip(1).collect();

    let interactive = dotfiles_pwsh::interactive(&args, std::io::stdin().is_terminal());
    let mut pwsh = dotfiles_pwsh::launch(&prefix, &binary, &tmp, &args, interactive);
    dotfiles_termux::exec(&mut pwsh, "pwsh");
}

#[cfg(not(unix))]
fn main() {
    eprintln!("pwsh: this launcher runs on Termux only");
    std::process::exit(1);
}
