//! The decisions behind the `Dotfiles/PSModule` DSC resource, which keeps a
//! list of PowerShell modules installed from a `NuGet` v2 feed such as the
//! PowerShell Gallery. Reading what the feed and `PSResourceGet` write is pure
//! here; fetching, running pwsh and touching files are the caller's concern.

pub mod gallery;
pub mod instance;
pub mod record;
pub mod script;
pub mod wanted;
