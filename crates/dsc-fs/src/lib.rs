//! The decisions behind the filesystem DSC resources `dsc-fs` runs:
//! `Dotfiles/Symlink`, which owns one symbolic link, `Dotfiles/SymlinkList`,
//! and `Dotfiles/FilePurge`, which keeps a directory free of files with one
//! extension. Each reaches the filesystem through its `Effects`, which the
//! binary carries out.

pub mod file_purge;
pub mod symlink;
pub mod symlink_list;
