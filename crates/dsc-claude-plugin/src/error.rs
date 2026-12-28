//! Why a `Dotfiles/ClaudeMarketplace` or `Dotfiles/ClaudePlugin` operation
//! failed, which `render` words for dsc.

use std::io;

/// Why an operation failed.
#[derive(Debug)]
pub enum Error {
    /// No `claude` was found on PATH.
    ClaudeMissing { source: which::Error },
    /// `claude` couldn't be run.
    ClaudeUnrunnable { source: io::Error },
    /// `claude` run with `args` failed, after printing `printed` to its
    /// stderr.
    ClaudeFailed { args: Vec<String>, printed: String },
    /// `claude plugin marketplace list` printed something other than its
    /// JSON listing.
    MarketplacesUnparsable { source: serde_json::Error },
    /// `claude plugin list` printed something other than its JSON listing.
    PluginsUnparsable { source: serde_json::Error },
    /// An instance keeps a marketplace added without naming its repo.
    NoRepo,
    /// Marketplace `name` is added from `from`, a GitHub repo or `None` for
    /// another kind of source, where the instance declares `repo`.
    MarketplaceFromElsewhere {
        name: String,
        from: Option<String>,
        repo: String,
    },
    /// Claude doesn't list marketplace `name` after `set` added it.
    MarketplaceMissingAfterAdd { name: String },
    /// Claude still lists marketplace `name` after `set` removed it.
    MarketplaceLeftAfterRemove { name: String },
    /// Claude doesn't list `plugin` after `set` installed it.
    PluginMissingAfterInstall { plugin: String },
    /// Claude still lists `plugin` after `set` uninstalled it.
    PluginLeftAfterUninstall { plugin: String },
}
