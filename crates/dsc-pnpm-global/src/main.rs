//! `dsc-pnpm-global`: the `Dotfiles/PnpmGlobal` DSC resource, which keeps a
//! list of pnpm global packages installed at pinned versions, or absent. dsc
//! runs it per instance as `get`, `test` or `set`, passing the instance as
//! JSON; see dsc-pnpm-global.dsc.resource.json beside this crate's manifest.

use dotfiles_dsc_pnpm_global::effects::Effects;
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

/// The resource's effects as the binary has them: pnpm as PATH finds it, and
/// progress on stderr where dsc reads it.
struct Live;

impl Live {
    /// A pnpm command, with `home` in its environment when given. pnpm is
    /// found through PATH as `which` resolves it, so a `pnpm.cmd` or
    /// `pnpm.exe` serves on Windows.
    fn command(home: Option<&str>) -> Result<Command, String> {
        let inherited: Vec<PathBuf> =
            std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect();
        let search = search_path(home.map(Path::new), &inherited);
        let path: OsString = std::env::join_paths(&search)
            .map_err(|error| format!("couldn't build PATH: {error}"))?;
        let cwd = std::env::current_dir().map_err(|error| error.to_string())?;
        let program = which::which_in("pnpm", Some(&path), cwd)
            .map_err(|error| format!("couldn't find pnpm: {error}"))?;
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
    fn pnpm(&self, home: Option<&str>, args: &[String]) -> Result<String, String> {
        let output = Self::command(home)?
            .args(args)
            .output()
            .map_err(|error| format!("couldn't run pnpm: {error}"))?;
        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).into_owned())
        } else {
            Err(format!(
                "pnpm {} failed: {}",
                args.join(" "),
                String::from_utf8_lossy(&output.stderr).trim()
            ))
        }
    }

    fn report(&self, event: Event) {
        LOG.info(&render(&event));
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run(NAME, &PnpmGlobal::new(Live), String::clone)
}
