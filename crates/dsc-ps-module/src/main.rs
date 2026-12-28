//! `dsc-ps-module`: the `Dotfiles/PSModule` DSC resource, which keeps a list
//! of PowerShell modules installed at pinned versions from a `NuGet` v2 feed.
//! dsc runs it per instance as `get`, `test` or `set`, passing the instance as
//! JSON; see dsc-ps-module.dsc.resource.json beside this crate's manifest.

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

/// `module` as a message names it: its name and version.
fn named(module: &Module) -> String {
    format!("{} {}", module.name, module.version)
}

/// `error` worded for dsc, which quotes it to whoever ran the configuration.
fn render_error(error: &Error) -> String {
    match error {
        Error::NoHome => "HOME isn't set".to_owned(),
        Error::NoDocuments { status } => format!("couldn't find the Documents folder: {status:#x}"),
        Error::FeedEntryUnparsable { source } => {
            format!("couldn't read the feed's entry: {source}")
        }
        Error::HashAlgorithmUnsupported { algorithm } => {
            format!("the feed hashes with {algorithm:?}, where SHA512 is expected")
        }
        Error::HashUndecodable { source } => format!("couldn't read the feed's hash: {source}"),
        Error::NoHash => "the feed publishes no hash".to_owned(),
        Error::DependenciesUncovered {
            module,
            dependencies,
        } => format!(
            "{module} depends on {}, which this run doesn't install",
            dependencies.join(", ")
        ),
        Error::CacheUncreatable { source } => format!("couldn't make a cache: {source}"),
        Error::CacheUnnamed => "the cache has no name".to_owned(),
        Error::PackageUndownloadable { module, source } => format!(
            "{}: {}",
            named(module),
            dotfiles_dsc_install::render::render_error(source)
        ),
        Error::PwshMissing { source } => format!("couldn't find pwsh: {source}"),
        Error::PwshUnrunnable { source } => format!("couldn't run pwsh: {source}"),
        Error::InstallFailed { printed } => format!("Install-PSResource failed: {printed}"),
        Error::LeftUninstalled { modules } => format!(
            "Install-PSResource left {} uninstalled",
            modules.iter().map(named).collect::<Vec<_>>().join(", ")
        ),
        Error::RecordUnreadable { path, source } => {
            format!("couldn't read {}: {source}", path.display())
        }
        Error::RecordUnwritable { path, source } => {
            format!("couldn't write {}: {source}", path.display())
        }
        Error::RecordUnparsable { source } => format!("couldn't read the record: {source}"),
        Error::RecordPropertyMissing { name } => format!("the record has no {name}"),
        Error::InstallStep(error) => dotfiles_dsc_install::render::render_error(error),
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run("dsc-ps-module", &PSModule::new(Live), render_error)
}

#[cfg(test)]
mod tests {
    use super::render_error;
    use dotfiles_dsc_ps_module::error::Error;
    use dotfiles_dsc_ps_module::wanted::Module;
    use std::io;
    use std::path::PathBuf;

    fn module(name: &str) -> Module {
        Module {
            name: name.to_owned(),
            version: "1.0.0".to_owned(),
        }
    }

    fn denied() -> io::Error {
        io::Error::other("access denied")
    }

    #[test]
    fn words_a_missing_documents_folder_by_its_status() {
        let error = Error::NoDocuments {
            status: i32::from_ne_bytes(0x8007_0002_u32.to_ne_bytes()),
        };
        assert_eq!(
            render_error(&error),
            "couldn't find the Documents folder: 0x80070002"
        );
    }

    #[test]
    fn words_an_entry_that_is_not_xml() {
        let source = roxmltree::Document::parse("Not Found").expect_err("not XML");
        let error = Error::FeedEntryUnparsable { source };
        assert_eq!(
            render_error(&error),
            "couldn't read the feed's entry: unknown token at 1:1"
        );
    }

    #[test]
    fn words_an_uncreatable_cache() {
        let error = Error::CacheUncreatable { source: denied() };
        assert_eq!(render_error(&error), "couldn't make a cache: access denied");
    }

    #[test]
    fn words_a_cache_without_a_name() {
        assert_eq!(render_error(&Error::CacheUnnamed), "the cache has no name");
    }

    #[test]
    fn words_a_package_that_could_not_be_downloaded_by_its_module() {
        let error = Error::PackageUndownloadable {
            module: module("tool"),
            source: dotfiles_dsc_install::error::Error::DownloadUnreadable { source: denied() },
        };
        assert_eq!(
            render_error(&error),
            "tool 1.0.0: couldn't read the download: access denied"
        );
    }

    #[test]
    fn words_a_failed_install() {
        let error = Error::InstallFailed {
            printed: "no such module".to_owned(),
        };
        assert_eq!(
            render_error(&error),
            "Install-PSResource failed: no such module"
        );
    }

    #[test]
    fn words_each_module_left_uninstalled() {
        let error = Error::LeftUninstalled {
            modules: vec![module("tool"), module("other")],
        };
        assert_eq!(
            render_error(&error),
            "Install-PSResource left tool 1.0.0, other 1.0.0 uninstalled"
        );
    }

    #[test]
    fn words_an_unreadable_record() {
        let error = Error::RecordUnreadable {
            path: PathBuf::from("PSGetModuleInfo.xml"),
            source: denied(),
        };
        assert_eq!(
            render_error(&error),
            "couldn't read PSGetModuleInfo.xml: access denied"
        );
    }

    #[test]
    fn words_an_unwritable_record() {
        let error = Error::RecordUnwritable {
            path: PathBuf::from("PSGetModuleInfo.xml"),
            source: denied(),
        };
        assert_eq!(
            render_error(&error),
            "couldn't write PSGetModuleInfo.xml: access denied"
        );
    }

    #[test]
    fn words_a_record_without_a_property() {
        let error = Error::RecordPropertyMissing {
            name: "Repository".to_owned(),
        };
        assert_eq!(render_error(&error), "the record has no Repository");
    }
}
