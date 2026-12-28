//! Why a `Dotfiles/PSModule` operation failed, as data, with each message
//! wording only its own part and leaving its cause to its source.

use crate::wanted::Module;
use std::io;
use std::path::PathBuf;

/// Why an operation failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// `HOME` isn't set, so the module root has no path.
    #[error("HOME isn't set")]
    NoHome,
    /// Windows couldn't find the Documents folder, answering `status`.
    #[error("couldn't find the Documents folder: {status:#x}")]
    NoDocuments { status: i32 },
    /// The feed's entry for a module isn't XML.
    #[error("couldn't read the feed's entry")]
    FeedEntryUnparsable { source: roxmltree::Error },
    /// The feed hashes its packages with `algorithm`, not SHA512.
    #[error("the feed hashes with {algorithm:?}, where SHA512 is expected")]
    HashAlgorithmUnsupported { algorithm: String },
    /// The feed's hash isn't base64.
    #[error("couldn't read the feed's hash")]
    HashUndecodable { source: base64::DecodeError },
    /// The feed publishes no hash for a package.
    #[error("the feed publishes no hash")]
    NoHash,
    /// `module` depends on `dependencies`, which this run doesn't install.
    #[error(
        "{module} depends on {}, which this run doesn't install",
        dependencies.join(", ")
    )]
    DependenciesUncovered {
        module: String,
        dependencies: Vec<String>,
    },
    /// The cache for the run's packages couldn't be created.
    #[error("couldn't make a cache")]
    CacheUncreatable { source: io::Error },
    /// The cache has no name to register it under.
    #[error("the cache has no name")]
    CacheUnnamed,
    /// The package of `module` couldn't be downloaded.
    #[error("{}", named(module))]
    PackageUndownloadable {
        module: Module,
        source: dotfiles_dsc_install::error::Error,
    },
    /// pwsh isn't on PATH.
    #[error("couldn't find pwsh")]
    PwshMissing { source: which::Error },
    /// pwsh couldn't be run.
    #[error("couldn't run pwsh")]
    PwshUnrunnable { source: io::Error },
    /// `Install-PSResource` failed, after printing `printed` to its stderr.
    #[error("Install-PSResource failed: {printed}")]
    InstallFailed { printed: String },
    /// `Install-PSResource` left `modules` uninstalled.
    #[error("Install-PSResource left {} uninstalled", listed(modules))]
    LeftUninstalled { modules: Vec<Module> },
    /// The install record at `path` couldn't be read.
    #[error("couldn't read {}", path.display())]
    RecordUnreadable { path: PathBuf, source: io::Error },
    /// The install record at `path` couldn't be written.
    #[error("couldn't write {}", path.display())]
    RecordUnwritable { path: PathBuf, source: io::Error },
    /// An install record isn't XML.
    #[error("couldn't read the record")]
    RecordUnparsable { source: roxmltree::Error },
    /// An install record has no property `name`.
    #[error("the record has no {name}")]
    RecordPropertyMissing { name: String },
    /// A step the install library takes failed: fetching the feed's entry.
    #[error(transparent)]
    InstallStep(dotfiles_dsc_install::error::Error),
}

/// `module` as a message names it: its name and version.
fn named(module: &Module) -> String {
    format!("{} {}", module.name, module.version)
}

/// `modules` as a message lists them.
fn listed(modules: &[Module]) -> String {
    modules.iter().map(named).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    use super::Error;
    use crate::wanted::Module;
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
            error.to_string(),
            "couldn't find the Documents folder: 0x80070002"
        );
    }

    #[test]
    fn words_an_entry_that_is_not_xml() {
        let source = roxmltree::Document::parse("Not Found").expect_err("not XML");
        let error = Error::FeedEntryUnparsable { source };
        assert_eq!(error.to_string(), "couldn't read the feed's entry");
    }

    #[test]
    fn words_an_uncreatable_cache() {
        let error = Error::CacheUncreatable { source: denied() };
        assert_eq!(error.to_string(), "couldn't make a cache");
    }

    #[test]
    fn words_a_cache_without_a_name() {
        assert_eq!(Error::CacheUnnamed.to_string(), "the cache has no name");
    }

    #[test]
    fn words_a_package_that_could_not_be_downloaded_by_its_module() {
        let error = Error::PackageUndownloadable {
            module: module("tool"),
            source: dotfiles_dsc_install::error::Error::DownloadUnreadable { source: denied() },
        };
        assert_eq!(error.to_string(), "tool 1.0.0");
    }

    #[test]
    fn keeps_why_a_package_could_not_be_downloaded_as_its_source() {
        let error = Error::PackageUndownloadable {
            module: module("tool"),
            source: dotfiles_dsc_install::error::Error::DownloadUnreadable { source: denied() },
        };
        assert_eq!(
            std::error::Error::source(&error).map(ToString::to_string),
            Some("couldn't read the download".to_owned())
        );
    }

    #[test]
    fn words_a_failed_install() {
        let error = Error::InstallFailed {
            printed: "no such module".to_owned(),
        };
        assert_eq!(
            error.to_string(),
            "Install-PSResource failed: no such module"
        );
    }

    #[test]
    fn words_each_module_left_uninstalled() {
        let error = Error::LeftUninstalled {
            modules: vec![module("tool"), module("other")],
        };
        assert_eq!(
            error.to_string(),
            "Install-PSResource left tool 1.0.0, other 1.0.0 uninstalled"
        );
    }

    #[test]
    fn words_an_unreadable_record() {
        let error = Error::RecordUnreadable {
            path: PathBuf::from("PSGetModuleInfo.xml"),
            source: denied(),
        };
        assert_eq!(error.to_string(), "couldn't read PSGetModuleInfo.xml");
    }

    #[test]
    fn words_an_unwritable_record() {
        let error = Error::RecordUnwritable {
            path: PathBuf::from("PSGetModuleInfo.xml"),
            source: denied(),
        };
        assert_eq!(error.to_string(), "couldn't write PSGetModuleInfo.xml");
    }

    #[test]
    fn words_a_record_without_a_property() {
        let error = Error::RecordPropertyMissing {
            name: "Repository".to_owned(),
        };
        assert_eq!(error.to_string(), "the record has no Repository");
    }
}
