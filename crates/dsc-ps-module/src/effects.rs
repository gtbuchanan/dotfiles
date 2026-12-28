//! What the `Dotfiles/PSModule` resource needs from outside the process. The
//! binary implements it with the host's module root, curl and pwsh; tests
//! replace it.

use crate::error::Error;
use crate::wanted::Module;
use dotfiles_dsc_install::digest::Digest;
use std::path::{Path, PathBuf};

/// What the resource needs from outside the process.
pub trait Effects {
    /// Where `Install-PSResource -Scope CurrentUser` puts modules.
    ///
    /// # Errors
    ///
    /// When the host doesn't say.
    fn root(&self) -> Result<PathBuf, Error>;

    /// The feed's entry at `url`.
    ///
    /// # Errors
    ///
    /// When it can't be fetched.
    fn metadata(&self, url: &str) -> Result<String, Error>;

    /// Downloads `url` to `file`, checked against `digest`.
    ///
    /// # Errors
    ///
    /// When the download fails or doesn't match.
    fn download(&self, url: &str, file: &Path, digest: &Digest) -> Result<(), Error>;

    /// Installs `modules` from the `.nupkg` files in `cache`, registered for
    /// the run as the repository `repository`.
    ///
    /// # Errors
    ///
    /// When the install fails.
    fn install(&self, cache: &Path, repository: &str, modules: &[Module]) -> Result<(), Error>;
}
