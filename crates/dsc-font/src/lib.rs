//! The decisions behind the `Dotfiles/Font` DSC resource, which makes the font
//! files in a directory available to the OS: registered with Windows, or on
//! Termux, linked as the terminal's font.

pub mod files;
pub mod registry;
pub mod termux;
