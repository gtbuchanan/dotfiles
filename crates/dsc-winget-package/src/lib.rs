//! The decisions behind the `Dotfiles/WinGetPackage` DSC resource, which
//! keeps a list of winget packages installed, or absent. Reading what winget
//! prints is pure here; running winget is the caller's concern.

mod check;
mod import;
mod package;
mod unsettled;

pub use check::{exported, installed, listed};
pub use import::{SourceDetails, import_args, import_document, source_details};
pub use package::{Package, Pinned};
pub use unsettled::{Unsettled, ids, uninstalls, unsettled};
