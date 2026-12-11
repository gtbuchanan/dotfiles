//! Termux's `bw`: runs the Bitwarden CLI with a cached session in its
//! environment and nowhere else, and manages that cache as `bw session`.

pub mod app;
pub mod bw;
#[cfg(test)]
mod fake;
pub mod invocation;
pub mod prompt;
pub mod session;
