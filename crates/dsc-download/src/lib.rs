//! The logic behind the `Dotfiles/Download` DSC resource, apart from the
//! fetches and install steps `dotfiles-dsc-install` takes, which reach it
//! through `effects::Effects`.

pub mod effects;
pub mod error;
pub mod event;
mod instance;
mod plan;
pub mod record;
pub mod resource;
pub mod source;
pub mod sums;
