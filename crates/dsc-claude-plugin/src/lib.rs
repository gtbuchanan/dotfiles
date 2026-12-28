//! The decisions behind the `Dotfiles/ClaudeMarketplace` and
//! `Dotfiles/ClaudePlugin` DSC resources, which keep Claude Code's
//! user-scope plugin marketplaces and plugins as declared. Reading what
//! `claude` lists is pure here; running it is the `claude` module's job.

pub mod claude;
pub mod error;
pub mod marketplace;
pub mod plugin;
pub mod render;
pub mod store;
