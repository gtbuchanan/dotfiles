//! `dsc-glibc-patch`: the `Dotfiles.Termux/GlibcPatch` DSC resource, which
//! keeps a glibc binary's ELF interpreter pointed at glibc-runner's loader,
//! the way `grun -c` patches it, so it runs on Termux without `grun`. dsc runs
//! it per instance as `get`, `test` or `set`, passing the instance as JSON;
//! see dsc-glibc-patch.dsc.resource.json beside this crate's manifest.

use dotfiles_dsc_glibc_patch::effects::Effects;
use dotfiles_dsc_glibc_patch::error::{Error, Unreadable};
use dotfiles_dsc_glibc_patch::resource::GlibcPatch;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

/// The resource's effects as the binary has them: the Termux environment,
/// the machine it was built for, and grun as PATH finds it.
struct Live;

impl Effects for Live {
    fn prefix(&self) -> Result<PathBuf, Error> {
        std::env::var_os("TERMUX__PREFIX")
            .or_else(|| std::env::var_os("PREFIX"))
            .map(PathBuf::from)
            .ok_or(Error::NoPrefix)
    }

    fn arch(&self) -> &str {
        std::env::consts::ARCH
    }

    fn grun(&self, path: &Path) -> Result<(), Error> {
        let output = Command::new("grun")
            .arg("-c")
            .arg(path)
            .output()
            .map_err(|source| Error::GrunUnrunnable { source })?;
        if output.status.success() {
            Ok(())
        } else {
            Err(Error::GrunFailed {
                printed: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
            })
        }
    }
}

/// `error` as the line dsc shows.
fn render_error(error: &Error) -> String {
    match error {
        Error::NoPrefix => "neither TERMUX__PREFIX nor PREFIX is set".to_owned(),
        Error::GrunUnrunnable { source } => format!("couldn't run grun: {source}"),
        Error::GrunFailed { printed } => format!("grun -c failed: {printed}"),
        Error::NoLoader { arch } => format!("glibc-runner has no loader for {arch}"),
        Error::Unopenable { path, source } => format!("couldn't open {}: {source}", path.display()),
        Error::Unreadable { path, why } => {
            let why = match why {
                Unreadable::Elf(error) => format!("couldn't read the ELF binary: {error}"),
                Unreadable::Interpreter(error) => format!("couldn't read the interpreter: {error}"),
                Unreadable::NotUtf8(error) => format!("the interpreter isn't UTF-8: {error}"),
            };
            format!("{}: {why}", path.display())
        }
        Error::StaticallyLinked { path } => format!(
            "{} is statically linked, with no interpreter to patch",
            path.display()
        ),
        Error::Unpatched { path } => {
            format!("grun -c left {} naming another interpreter", path.display())
        }
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run("dsc-glibc-patch", &GlibcPatch::new(Live), render_error)
}

#[cfg(test)]
mod tests {
    use super::render_error;
    use dotfiles_dsc_glibc_patch::error::{Error, Unreadable};
    use std::path::PathBuf;

    #[test]
    fn words_grun_failing_with_what_it_printed() {
        assert_eq!(
            render_error(&Error::GrunFailed {
                printed: "no space left".to_owned()
            }),
            "grun -c failed: no space left"
        );
    }

    #[test]
    fn words_a_binary_it_could_not_open_with_its_path() {
        assert_eq!(
            render_error(&Error::Unopenable {
                path: PathBuf::from("/usr/bin/tool"),
                source: std::io::Error::other("denied")
            }),
            "couldn't open /usr/bin/tool: denied"
        );
    }

    #[test]
    fn words_an_unreadable_binary_behind_its_path() {
        assert_eq!(
            render_error(&Error::Unreadable {
                path: PathBuf::from("/usr/bin/tool"),
                why: Unreadable::Elf("bad magic".to_owned())
            }),
            "/usr/bin/tool: couldn't read the ELF binary: bad magic"
        );
    }

    #[test]
    fn words_a_statically_linked_binary() {
        assert_eq!(
            render_error(&Error::StaticallyLinked {
                path: PathBuf::from("/usr/bin/tool")
            }),
            "/usr/bin/tool is statically linked, with no interpreter to patch"
        );
    }

    #[test]
    fn words_a_binary_grun_left_unpatched() {
        assert_eq!(
            render_error(&Error::Unpatched {
                path: PathBuf::from("/usr/bin/tool")
            }),
            "grun -c left /usr/bin/tool naming another interpreter"
        );
    }
}
