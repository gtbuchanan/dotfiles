//! Why a `Dotfiles.Termux/Package` operation failed, as data: the binary
//! words it for dsc.

/// Why an operation failed.
#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    /// An effect failed, carrying what the binary made of it.
    Effect(String),
    /// `pkg install` left `packages` missing.
    StillMissing { packages: Vec<String> },
}
