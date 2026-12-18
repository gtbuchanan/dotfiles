//! An `SSH_ASKPASS` helper: answers ssh's prompts with native dialogs, and
//! a host's password from the Bitwarden vault where it holds one.

pub mod app;
pub mod credential;
pub mod prompt;
#[cfg(unix)]
pub mod termux;
pub mod vault;
#[cfg(windows)]
pub mod windows;
