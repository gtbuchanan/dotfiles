//! The decisions behind the filesystem DSC resources `dsc-fs` runs:
//! `Dotfiles/Symlink`, which owns one symbolic link, and
//! `Dotfiles/SymlinkList`. Each reaches the filesystem through its `Effects`,
//! which the binary carries out with `dotfiles_symlink`.

pub use dotfiles_symlink::{Error, Found};

pub mod symlink;
pub mod symlink_list;
