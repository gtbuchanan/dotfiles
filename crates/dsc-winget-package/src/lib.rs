//! The decisions behind the `Dotfiles/WinGetPackage` DSC resource, which
//! keeps a list of winget packages installed, or absent. Reading what winget
//! prints is pure here; running winget reaches it through
//! `effects::Effects`.

mod check;
pub mod effects;
pub mod error;
pub mod event;
#[cfg(test)]
mod fixtures;
mod import;
mod instance;
mod package;
mod plan;
pub mod resource;
mod unsettled;

pub use check::{exported, installed, listed};
pub use import::{SourceDetails, import_args, import_document, source_details};
pub use package::{Package, Pinned};
pub use unsettled::{Unsettled, ids, uninstalls, unsettled};

/// The source `winget export` covers, and the one a package comes from when
/// an instance names none.
pub const WINGET: &str = "winget";
