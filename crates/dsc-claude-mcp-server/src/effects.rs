//! What the `Dotfiles/ClaudeMcpServer` resource needs from outside the
//! process. The binary implements it with Claude's config file and `claude`;
//! tests replace it.

/// What the resource needs from outside the process.
pub trait Effects {
    /// The contents of Claude's config file, or `None` when it doesn't exist.
    ///
    /// # Errors
    ///
    /// When the home directory can't be found, or the file can't be read.
    fn config(&self) -> Result<Option<String>, String>;

    /// Runs `claude` with `args`.
    ///
    /// # Errors
    ///
    /// When it can't be found or run, or fails.
    fn claude(&self, args: &[String]) -> Result<(), String>;
}
