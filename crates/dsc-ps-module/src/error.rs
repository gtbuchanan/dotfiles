//! Why a `Dotfiles/PSModule` operation failed, which the binary words for
//! dsc.

use crate::wanted::Module;
use std::io;
use std::path::PathBuf;

/// Why an operation failed.
#[derive(Debug)]
pub enum Error {
    /// `HOME` isn't set, so the module root has no path.
    NoHome,
    /// Windows couldn't find the Documents folder, answering `status`.
    NoDocuments { status: i32 },
    /// The feed's entry for a module isn't XML.
    FeedEntryUnparsable { source: roxmltree::Error },
    /// The feed hashes its packages with `algorithm`, not SHA512.
    HashAlgorithmUnsupported { algorithm: String },
    /// The feed's hash isn't base64.
    HashUndecodable { source: base64::DecodeError },
    /// The feed publishes no hash for a package.
    NoHash,
    /// `module` depends on `dependencies`, which this run doesn't install.
    DependenciesUncovered {
        module: String,
        dependencies: Vec<String>,
    },
    /// The cache for the run's packages couldn't be created.
    CacheUncreatable { source: io::Error },
    /// The cache has no name to register it under.
    CacheUnnamed,
    /// The package of `module` couldn't be downloaded.
    PackageUndownloadable {
        module: Module,
        source: dotfiles_dsc_install::error::Error,
    },
    /// pwsh isn't on PATH.
    PwshMissing { source: which::Error },
    /// pwsh couldn't be run.
    PwshUnrunnable { source: io::Error },
    /// `Install-PSResource` failed, after printing `printed` to its stderr.
    InstallFailed { printed: String },
    /// `Install-PSResource` left `modules` uninstalled.
    LeftUninstalled { modules: Vec<Module> },
    /// The install record at `path` couldn't be read.
    RecordUnreadable { path: PathBuf, source: io::Error },
    /// The install record at `path` couldn't be written.
    RecordUnwritable { path: PathBuf, source: io::Error },
    /// An install record isn't XML.
    RecordUnparsable { source: roxmltree::Error },
    /// An install record has no property `name`.
    RecordPropertyMissing { name: String },
    /// A step the install library takes failed: fetching the feed's entry.
    InstallStep(dotfiles_dsc_install::error::Error),
}
