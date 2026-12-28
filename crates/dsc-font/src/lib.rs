//! The logic behind the `Dotfiles/Font` DSC resource, which makes the font
//! files in a directory available to the OS: registered with Windows, or on
//! Termux, linked as the terminal's font. The platform, Windows' registry and
//! Termux's reload reach it through `effects::Effects`.

pub mod effects;
pub mod error;
pub mod files;
mod instance;
mod plan;
pub mod registry;
pub mod resource;
pub mod termux;
mod termux_font;
