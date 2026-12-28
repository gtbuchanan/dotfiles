//! The logic behind the `Dotfiles/PSModule` DSC resource, which keeps a list
//! of PowerShell modules installed from a `NuGet` v2 feed such as the
//! PowerShell Gallery. Fetching and running pwsh reach it through
//! `effects::Effects`.

pub mod effects;
pub mod error;
#[cfg(test)]
mod fixtures;
pub mod gallery;
pub mod instance;
mod plan;
pub mod record;
pub mod resource;
pub mod script;
pub mod wanted;
