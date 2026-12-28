//! What the `Dotfiles.Termux/Deb` resource needs from outside the process. The
//! binary implements it with `dpkg-query` and `apt-get`; tests replace it.

use crate::error::Error;
use std::ffi::OsString;

/// What the resource needs from outside the process.
pub trait Effects {
    /// What `dpkg-query` prints about `package` in `QUERY_FORMAT`.
    ///
    /// # Errors
    ///
    /// When `dpkg-query` can't be run. One that exits nonzero, as it does
    /// for a package it doesn't know, is no error.
    fn query(&self, package: &str) -> Result<String, Error>;

    /// Runs apt-get with `args`.
    ///
    /// # Errors
    ///
    /// When it can't be run, or fails.
    fn apt_get(&self, args: &[OsString]) -> Result<(), Error>;
}
