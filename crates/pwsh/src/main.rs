//! Termux's `pwsh`: runs PowerShell's glibc linux-arm64 build, since
//! Microsoft ships none for bionic. Its install script patches the binary to
//! glibc-runner's loader and points `current` at the pinned version.

#[cfg(unix)]
fn main() {
    use std::io::IsTerminal;

    let prefix = dotfiles_termux::prefix();
    let Some(home) = std::env::home_dir() else {
        eprintln!("pwsh: can't find the home directory PowerShell is installed under");
        std::process::exit(127);
    };
    let binary = home.join(".local/share/powershell/current/pwsh");
    let tmp = std::env::var_os("TMPDIR")
        .filter(|dir| !dir.is_empty())
        .map_or_else(|| prefix.join("tmp"), std::path::PathBuf::from);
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
