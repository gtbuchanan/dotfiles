//! `dsc-mise-install`: the `Dotfiles/MiseInstall` DSC resource, which keeps
//! every tool the global mise config pins installed. dsc runs it per instance
//! as `get`, `test` or `set`, passing the instance as JSON; see
//! dsc-mise-install.dsc.resource.json beside this crate's manifest.

use dotfiles_dsc_mise_install::effects::Effects;
use dotfiles_dsc_mise_install::error::Error;
use dotfiles_dsc_mise_install::event::Event;
use dotfiles_dsc_mise_install::resource::MiseInstall;
use dotfiles_dsc_resource::Log;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Output};

/// The name dsc knows the resource by, which its messages carry.
const NAME: &str = "dsc-mise-install";

const LOG: Log = Log::new(NAME);

/// `event` as the line dsc shows.
fn render(event: &Event) -> String {
    match event {
        Event::Installing { tools } => format!("installing {}", tools.join(" ")),
    }
}

/// `error` worded for dsc, which quotes it to whoever ran the configuration.
fn render_error(error: &Error) -> String {
    match error {
        Error::MiseUnrunnable { source } => format!("couldn't run mise: {source}"),
        Error::ListFailed { printed } => format!("mise ls failed: {printed}"),
        Error::ListingUnreadable { source } => format!("couldn't read mise ls's output: {source}"),
        Error::InstallFailed { printed } => format!("mise install failed: {printed}"),
        Error::LeftMissing { tools } => format!("mise install left {} missing", tools.join(", ")),
    }
}

/// Runs mise from `home` with `args`, keeping its output off this process's
/// stdout, which dsc reads as the result. From home, only the global config
/// is in scope, as a project's would pull its whole toolchain.
fn mise(home: &Path, args: &[&str]) -> Result<Output, Error> {
    Command::new("mise")
        .arg("-C")
        .arg(home)
        .args(args)
        .output()
        .map_err(|source| Error::MiseUnrunnable { source })
}

/// `output`'s stderr, trimmed, for an error to carry.
fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).trim().to_owned()
}

/// The resource's effects as the binary has them: mise as PATH finds it, run
/// from `home`, and progress on stderr where dsc reads it.
struct Live {
    home: PathBuf,
}

impl Effects for Live {
    fn list(&self) -> Result<String, Error> {
        let listing = mise(&self.home, &["ls", "--missing", "--json"])?;
        if listing.status.success() {
            Ok(String::from_utf8_lossy(&listing.stdout).into_owned())
        } else {
            Err(Error::ListFailed {
                printed: stderr(&listing),
            })
        }
    }

    fn install(&self) -> Result<(), Error> {
        let install = mise(&self.home, &["install"])?;
        if install.status.success() {
            Ok(())
        } else {
            Err(Error::InstallFailed {
                printed: stderr(&install),
            })
        }
    }

    fn report(&self, event: Event) {
        LOG.info(&render(&event));
    }
}

fn main() -> ExitCode {
    let Some(home) = std::env::home_dir() else {
        eprintln!("{NAME}: can't find the home directory");
        return ExitCode::FAILURE;
    };
    dotfiles_dsc_resource::run(NAME, &MiseInstall::new(Live { home }), render_error)
}

#[cfg(test)]
mod tests {
    use super::render_error;
    use dotfiles_dsc_mise_install::error::Error;

    #[test]
    fn words_mise_that_could_not_run() {
        let error = Error::MiseUnrunnable {
            source: std::io::Error::other("not found"),
        };
        assert_eq!(render_error(&error), "couldn't run mise: not found");
    }

    #[test]
    fn words_a_listing_that_is_not_json() {
        let source = serde_json::from_str::<serde_json::Value>("mise ERROR").expect_err("not JSON");
        let error = Error::ListingUnreadable { source };
        assert_eq!(
            render_error(&error),
            "couldn't read mise ls's output: expected value at line 1 column 1"
        );
    }

    #[test]
    fn words_every_pin_left_missing() {
        let error = Error::LeftMissing {
            tools: vec!["fzf@0.76.0".to_owned(), "jq@1.8.2".to_owned()],
        };
        assert_eq!(
            render_error(&error),
            "mise install left fzf@0.76.0, jq@1.8.2 missing"
        );
    }
}
