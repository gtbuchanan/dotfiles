//! `dsc-ps-module`: the `Dotfiles/PSModule` DSC resource, which keeps a list
//! of PowerShell modules installed at pinned versions from a `NuGet` v2 feed.
//! dsc runs it per instance as `get`, `test` or `set`, passing the instance as
//! JSON. `dsc-ps-module manifest` prints the resource manifest dsc discovers
//! it by.

use dotfiles_dsc_install::digest::Digest;
use dotfiles_dsc_install::fetch;
use dotfiles_dsc_ps_module::effects::Effects;
use dotfiles_dsc_ps_module::error::Error;
use dotfiles_dsc_ps_module::resource::PSModule;
use dotfiles_dsc_ps_module::script;
use dotfiles_dsc_ps_module::wanted::Module;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

mod root;

/// The resource's effects as the binary has them: the host's module root,
/// the feed through curl, and the install through pwsh.
struct Live;

impl Effects for Live {
    fn root(&self) -> Result<PathBuf, Error> {
        root::find()
    }

    fn metadata(&self, url: &str) -> Result<String, Error> {
        fetch::text(url, &[]).map_err(Error::InstallStep)
    }

    fn download(&self, url: &str, file: &Path, digest: &Digest) -> Result<(), Error> {
        fetch::download(url, file, digest).map_err(Error::InstallStep)
    }

    /* pwsh's output is captured, so it stays off this process's stdout,
     * which dsc reads as the result. */
    fn install(&self, cache: &Path, repository: &str, modules: &[Module]) -> Result<(), Error> {
        let pwsh = which::which("pwsh").map_err(|source| Error::PwshMissing { source })?;
        let script = script::install(repository, &cache.to_string_lossy(), modules);
        let output = Command::new(pwsh)
            .args([
                "-NoLogo",
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                &script,
            ])
            .output()
            .map_err(|source| Error::PwshUnrunnable { source })?;
        if output.status.success() {
            Ok(())
        } else {
            Err(Error::InstallFailed {
                printed: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
            })
        }
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run_with_manifest(
        "dsc-ps-module",
        env!("CARGO_PKG_VERSION"),
        &PSModule::new(Live),
        dotfiles_dsc_resource::render_chain,
    )
}
