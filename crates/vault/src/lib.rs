//! Resolves a service's address and token from a Bitwarden vault item, and
//! keeps the pair in a cache sealed to the platform's credential store.

pub mod app;
pub mod bw;
pub mod cache;
pub mod cli;
pub mod instance;
pub mod profile;
pub mod report;
pub mod resolve;
pub mod seal;
pub mod select;
pub mod store;
pub mod system;
