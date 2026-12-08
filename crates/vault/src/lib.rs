//! Resolves a service's address and token from a Bitwarden vault item, and
//! keeps the pair in a cache sealed to the platform's credential store.

pub mod cache;
pub mod profile;
pub mod seal;
pub mod select;
pub mod store;
