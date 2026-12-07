//! Termux's `docker`: mounts `~/code` in the Terminal app's VM and points
//! docker at the daemon there, unless the caller picked another daemon.

#[cfg(unix)]
fn main() {
    use dotfiles_docker::{Route, VM_HOST, route};
    use std::process::Command;

    let var = std::env::var_os;

    let mut docker = Command::new(dotfiles_termux::bin(&dotfiles_termux::prefix(), "docker"));
    docker.args(std::env::args_os().skip(1));

    if route(
        var("DOCKER_HOST").as_deref(),
        var("DOCKER_CONTEXT").as_deref(),
    ) == Route::ThroughVm
    {
        /* `avf mount` starts the VM and mounts ~/code at the same path, so a
         * bind mount from under ~/code names the same files on both sides. */
        dotfiles_termux::run_or_exit(Command::new("avf").arg("mount"), "avf");
        docker.env("DOCKER_HOST", VM_HOST);
    }

    dotfiles_termux::exec(&mut docker, "docker");
}

#[cfg(not(unix))]
fn main() {
    eprintln!("docker: this wrapper runs on Termux only");
    std::process::exit(1);
}
