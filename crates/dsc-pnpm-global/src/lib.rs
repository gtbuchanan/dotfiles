//! The decisions behind the `Dotfiles/PnpmGlobal` DSC resource, which keeps
//! a list of pnpm global packages installed at pinned versions, or absent.
//! Reading pnpm's answers is pure here; running pnpm is the caller's concern.

mod pnpm;
mod wanted;

pub use pnpm::{add_args, configured, installed, remove_args, search_path};
pub use wanted::{Package, Pinned, Wanted, outdated, present, wanted};
