//! The logic behind the `Dotfiles/GitHubReleaseAsset` DSC resource, apart from
//! the API calls it makes and the install steps `dotfiles-dsc-install` takes,
//! which reach it through `effects::Effects`.

pub mod auth;
pub mod effects;
pub mod error;
pub mod event;
mod instance;
mod plan;
pub mod record;
pub mod release;
pub mod resource;
