//! `dsc-pnpm-global`: the `Dotfiles/PnpmGlobal` DSC resource, which keeps a
//! list of pnpm global packages installed at pinned versions, or absent. dsc
//! runs it per instance as `get`, `test` or `set`, passing the instance as
//! JSON; see dsc-pnpm-global.dsc.resource.json beside this crate's manifest.

use dotfiles_dsc_pnpm_global::effects::Effects;
use dotfiles_dsc_pnpm_global::error::Error;
use dotfiles_dsc_pnpm_global::event::Event;
use dotfiles_dsc_pnpm_global::resource::PnpmGlobal;
use dotfiles_dsc_pnpm_global::search_path;
use dotfiles_dsc_resource::Log;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

/// The name dsc knows the resource by, which its messages carry.
const NAME: &str = "dsc-pnpm-global";

const LOG: Log = Log::new(NAME);

/// `event` as the line dsc shows.
fn render(event: &Event) -> String {
    match event {
        Event::Installing { packages } => format!("installing {}", packages.join(" ")),
    }
}

/// `error` as the line dsc shows.
fn render_error(error: &Error) -> String {
    match error {
        Error::SearchPathUnjoinable { source } => format!("couldn't build PATH: {source}"),
        Error::WorkingDirectoryUnreadable { source } => source.to_string(),
        Error::PnpmMissing { source } => format!("couldn't find pnpm: {source}"),
        Error::PnpmUnrunnable { source } => format!("couldn't run pnpm: {source}"),
        Error::PnpmFailed { args, printed } => format!("pnpm {} failed: {printed}", args.join(" ")),
        Error::ListingUnreadable { source } => format!("couldn't read pnpm ls output: {source}"),
        Error::ConfigUnreadable { source } => {
            format!("couldn't read pnpm config output: {source}")
        }
        Error::InstallSettingsOnAbsent => {
            "config and pnpmfile serve installs, which _exist false has none of".to_owned()
        }
        Error::HeldConfigUnread => "globalPackagesConfig wasn't read".to_owned(),
        Error::NoVersionToPin { name } => format!("{name} has no version to pin"),
        Error::VersionOnAbsent { name } => format!("{name} has a version, but _exist is false"),
        Error::ConfigLeftUnset => "pnpm doesn't hold the globalPackagesConfig just set".to_owned(),
        Error::RemoveLeftInstalled { names } => {
            format!("pnpm remove left {} installed", names.join(" "))
        }
        Error::AddLeftOffPin { names } => {
            format!("pnpm add left {} off its pinned version", names.join(" "))
        }
    }
}

/// The resource's effects as the binary has them: pnpm as PATH finds it, and
/// progress on stderr where dsc reads it.
struct Live;

impl Live {
    /// A pnpm command, with `home` in its environment when given. pnpm is
    /// found through PATH as `which` resolves it, so a `pnpm.cmd` or
    /// `pnpm.exe` serves on Windows.
    fn command(home: Option<&str>) -> Result<Command, Error> {
        let inherited: Vec<PathBuf> =
            std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect();
        let search = search_path(home.map(Path::new), &inherited);
        let path: OsString = std::env::join_paths(&search)
            .map_err(|source| Error::SearchPathUnjoinable { source })?;
        let cwd = std::env::current_dir()
            .map_err(|source| Error::WorkingDirectoryUnreadable { source })?;
        let program = which::which_in("pnpm", Some(&path), cwd)
            .map_err(|source| Error::PnpmMissing { source })?;
        let mut command = Command::new(program);
        if let Some(home) = home {
            command.env("PNPM_HOME", home).env("PATH", &path);
        }
        Ok(command)
    }
}

impl Effects for Live {
    /* pnpm's output is captured, so it stays off this process's stdout,
     * which dsc reads as the result. */
    fn pnpm(&self, home: Option<&str>, args: &[String]) -> Result<String, Error> {
        let output = Self::command(home)?
            .args(args)
            .output()
            .map_err(|source| Error::PnpmUnrunnable { source })?;
        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).into_owned())
        } else {
            Err(Error::PnpmFailed {
                args: args.to_vec(),
                printed: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
            })
        }
    }

    fn report(&self, event: Event) {
        LOG.info(&render(&event));
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run(NAME, &PnpmGlobal::new(Live), render_error)
}

#[cfg(test)]
mod tests {
    use super::render_error;
    use dotfiles_dsc_pnpm_global::error::Error;

    #[test]
    fn words_a_failed_run_with_its_arguments() {
        let error = Error::PnpmFailed {
            args: vec!["add".to_owned(), "-g".to_owned(), "tool@1.0.0".to_owned()],
            printed: "ERR_PNPM_FETCH_404".to_owned(),
        };
        assert_eq!(
            render_error(&error),
            "pnpm add -g tool@1.0.0 failed: ERR_PNPM_FETCH_404"
        );
    }

    #[test]
    fn words_a_package_with_a_version_on_an_absent_instance() {
        let error = Error::VersionOnAbsent {
            name: "tool".to_owned(),
        };
        assert_eq!(
            render_error(&error),
            "tool has a version, but _exist is false"
        );
    }

    #[test]
    fn words_every_package_left_installed() {
        let error = Error::RemoveLeftInstalled {
            names: vec!["a".to_owned(), "b".to_owned()],
        };
        assert_eq!(render_error(&error), "pnpm remove left a b installed");
    }

    #[test]
    fn words_every_package_left_off_its_pin() {
        let error = Error::AddLeftOffPin {
            names: vec!["a".to_owned(), "b".to_owned()],
        };
        assert_eq!(
            render_error(&error),
            "pnpm add left a b off its pinned version"
        );
    }
}
