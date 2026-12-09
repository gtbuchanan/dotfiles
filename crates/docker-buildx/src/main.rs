//! Termux's buildx CLI plugin: runs the static buildx a chezmoi external
//! fetches, since Termux's docker-cli ships without it.
//!
//! Docker builds buildx with stock Go, which reads its CA roots from the
//! standard Linux paths under /etc and finds none on Android, so every
//! registry call it makes itself fails to verify: imagetools, and the token
//! fetches a `BuildKit` build sends back to the client. Termux's docker-cli is
//! built with Termux's Go, which reads Termux's bundle already, so the fault
//! is buildx's alone and the fix lives here rather than in the docker
//! wrapper, which Compose bypasses.

#[cfg(unix)]
fn main() {
    use dotfiles_termux::{exec, prefix, ssl_cert_file};

    let Some(home) = std::env::home_dir() else {
        eprintln!("docker-buildx: can't find the home directory buildx is installed under");
        std::process::exit(127);
    };
    let cert = ssl_cert_file(std::env::var_os("SSL_CERT_FILE"), &prefix());
    exec(
        std::process::Command::new(home.join(".local/share/buildx/buildx"))
            .args(std::env::args_os().skip(1))
            .env("SSL_CERT_FILE", cert),
        "docker-buildx",
    );
}

#[cfg(not(unix))]
fn main() {
    eprintln!("docker-buildx: this launcher runs on Termux only");
    std::process::exit(1);
}
