#[cfg(unix)]
fn main() {
    let Some(home) = std::env::home_dir() else {
        eprintln!("avf: can't find the home directory");
        std::process::exit(1);
    };
    let vm = dotfiles_avf::Vm {
        prefix: dotfiles_termux::prefix(),
        home,
    };
    let subcommand = std::env::args_os().nth(1);
    let code = match subcommand.as_deref().and_then(std::ffi::OsStr::to_str) {
        Some("bootstrap") => dotfiles_avf::bootstrap(&vm),
        Some("up") => i32::from(!dotfiles_avf::up(&vm)),
        Some("provision") => dotfiles_avf::provision(&vm),
        Some("mount") => dotfiles_avf::mount(&vm),
        _ => {
            eprint!("{}", dotfiles_avf::USAGE);
            2
        }
    };
    std::process::exit(code);
}

#[cfg(not(unix))]
fn main() {
    eprintln!("avf: this command runs on Termux only");
    std::process::exit(1);
}
