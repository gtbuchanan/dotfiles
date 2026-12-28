//! `dsc-ps-module`: the `Dotfiles/PSModule` DSC resource, which keeps a list
//! of PowerShell modules installed at pinned versions from a `NuGet` v2 feed.
//! dsc runs it per instance as `get`, `test` or `set`, passing the instance as
//! JSON; see dsc-ps-module.dsc.resource.json beside this crate's manifest.

use dotfiles_dsc_install::digest::Digest;
use dotfiles_dsc_install::fetch;
use dotfiles_dsc_install::render::render_error;
use dotfiles_dsc_ps_module::effects::Effects;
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
    fn root(&self) -> Result<PathBuf, String> {
        root::find()
    }

    fn metadata(&self, url: &str) -> Result<String, String> {
        fetch::text(url, &[]).map_err(|error| render_error(&error))
    }

    fn download(&self, url: &str, file: &Path, digest: &Digest) -> Result<(), String> {
        fetch::download(url, file, digest).map_err(|error| render_error(&error))
    }

    /* pwsh's output is captured, so it stays off this process's stdout,
     * which dsc reads as the result. */
    fn install(&self, cache: &Path, repository: &str, modules: &[Module]) -> Result<(), String> {
        let pwsh = which::which("pwsh").map_err(|error| format!("couldn't find pwsh: {error}"))?;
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
            .map_err(|error| format!("couldn't run pwsh: {error}"))?;
        if output.status.success() {
            Ok(())
        } else {
            Err(format!(
                "Install-PSResource failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ))
        }
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run("dsc-ps-module", &PSModule::new(Live), String::clone)
}
