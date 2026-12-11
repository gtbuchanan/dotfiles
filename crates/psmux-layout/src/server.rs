//! Reaching the multiplexer server a layout belongs to.

use std::path::PathBuf;
use std::process::{Command, Stdio};

/// A multiplexer server, asked one command at a time.
pub trait Server {
    /// What `args` printed, when the server ran them successfully.
    fn run(&self, args: &[&str]) -> Option<String>;
}

/// The arguments that address the server named `namespace`.
///
/// `-L <name>` reaches a server started with that `-L`. The ordinary,
/// unnamed default server's socket leaf reads "default" too, but `-L
/// default` is a different, unrelated address: measured live, it reported
/// "no server running" for a server a bare `psmux ls` had just listed, and a
/// guessed `-S` path fell back to whichever server a bare call reaches, which
/// only looked like it worked. A bare call is what a real client uses to
/// reach the unnamed default, so "default" is addressed that way.
#[must_use]
pub fn address(namespace: &str) -> Vec<String> {
    if namespace == "default" {
        Vec::new()
    } else {
        vec!["-L".to_owned(), namespace.to_owned()]
    }
}

/// The multiplexer on PATH, and the server it addresses.
pub struct Psmux {
    bin: PathBuf,
    address: Vec<String>,
}

impl Psmux {
    /// The first of psmux, pmux and tmux on PATH, addressing `namespace`.
    /// psmux ships a `tmux` shim for other tools' benefit, so tmux comes last,
    /// where it is real tmux's answer when that is what runs.
    #[must_use]
    pub fn find(namespace: &str) -> Option<Self> {
        ["psmux", "pmux", "tmux"]
            .into_iter()
            .find_map(on_path)
            .map(|bin| Self {
                bin,
                address: address(namespace),
            })
    }
}

impl Server for Psmux {
    fn run(&self, args: &[&str]) -> Option<String> {
        let output = Command::new(&self.bin)
            .args(&self.address)
            .args(args)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        output
            .status
            .success()
            .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
    }
}

/// The first `name` on PATH, spelled with the platform's executable suffix.
/// `Command` on Windows searches System32 before PATH, so the search is done
/// here, on PATH alone.
#[must_use]
pub fn on_path(name: &str) -> Option<PathBuf> {
    let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|dir| dir.join(&file))
        .find(|candidate| candidate.is_file())
}

#[cfg(test)]
mod tests {
    use super::address;

    #[test]
    fn addresses_the_unnamed_default_server_with_a_bare_call() {
        assert_eq!(address("default"), Vec::<String>::new());
    }

    #[test]
    fn addresses_a_named_server_with_dash_l() {
        assert_eq!(address("custom"), ["-L", "custom"]);
    }
}
