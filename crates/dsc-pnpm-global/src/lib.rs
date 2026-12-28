//! The logic behind the `Dotfiles/PnpmGlobal` DSC resource, which keeps a
//! list of pnpm global packages installed at pinned versions, or absent.
//! Running pnpm reaches it through `effects::Effects`.

pub mod effects;
pub mod error;
pub mod event;
mod instance;
mod plan;
mod pnpm;
pub mod resource;
mod wanted;

pub use pnpm::{add_args, configured, installed, remove_args, search_path};
pub use wanted::{Package, Pinned, Wanted, outdated, present, wanted};
