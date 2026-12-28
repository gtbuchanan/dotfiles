//! Why a `Dotfiles/ClaudeMarketplace` or `Dotfiles/ClaudePlugin` operation
//! failed, as data, with each message wording only its own part and leaving
//! its cause to its source.

use std::io;

/// Why an operation failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// No `claude` was found on PATH.
    #[error("couldn't find claude")]
    ClaudeMissing { source: which::Error },
    /// `claude` couldn't be run.
    #[error("couldn't run claude")]
    ClaudeUnrunnable { source: io::Error },
    /// `claude` run with `args` failed, after printing `printed` to its
    /// stderr.
    #[error("claude {} failed: {printed}", args.join(" "))]
    ClaudeFailed { args: Vec<String>, printed: String },
    /// `claude plugin marketplace list` printed something other than its
    /// JSON listing.
    #[error("couldn't read Claude's marketplaces")]
    MarketplacesUnparsable { source: serde_json::Error },
    /// `claude plugin list` printed something other than its JSON listing.
    #[error("couldn't read Claude's plugins")]
    PluginsUnparsable { source: serde_json::Error },
    /// An instance keeps a marketplace added without naming its repo.
    #[error("a marketplace to keep added needs its repo")]
    NoRepo,
    /// Marketplace `name` is added from `from`, a GitHub repo or `None` for
    /// another kind of source, where the instance declares `repo`.
    #[error(
        "the {name} marketplace is added from {}, not {repo}; remove it to add it from \
         {repo}, and reinstall its plugins",
        from.as_deref().unwrap_or("a source other than GitHub")
    )]
    MarketplaceFromElsewhere {
        name: String,
        from: Option<String>,
        repo: String,
    },
    /// Claude doesn't list marketplace `name` after `set` added it.
    #[error(
        "Claude doesn't list the {name} marketplace after adding it; check that its \
         manifest names it so"
    )]
    MarketplaceMissingAfterAdd { name: String },
    /// Claude still lists marketplace `name` after `set` removed it.
    #[error(
        "Claude still lists the {name} marketplace after removing it from user settings; \
         another scope may declare it"
    )]
    MarketplaceLeftAfterRemove { name: String },
    /// Claude doesn't list `plugin` after `set` installed it.
    #[error("Claude doesn't hold {plugin} as declared after installing it")]
    PluginMissingAfterInstall { plugin: String },
    /// Claude still lists `plugin` after `set` uninstalled it.
    #[error("Claude doesn't hold {plugin} as declared after uninstalling it")]
    PluginLeftAfterUninstall { plugin: String },
}

#[cfg(test)]
mod tests {
    use super::Error;

    #[test]
    fn words_a_failed_run_with_its_arguments() {
        let error = Error::ClaudeFailed {
            args: vec!["plugin".to_owned(), "list".to_owned()],
            printed: "not logged in".to_owned(),
        };
        assert_eq!(
            error.to_string(),
            "claude plugin list failed: not logged in"
        );
    }

    #[test]
    fn words_a_marketplace_from_another_kind_of_source() {
        let error = Error::MarketplaceFromElsewhere {
            name: "lsps".to_owned(),
            from: None,
            repo: "Owner/lsps".to_owned(),
        };
        assert_eq!(
            error.to_string(),
            "the lsps marketplace is added from a source other than GitHub, not Owner/lsps; \
             remove it to add it from Owner/lsps, and reinstall its plugins"
        );
    }

    #[test]
    fn words_a_marketplace_from_another_repo() {
        let error = Error::MarketplaceFromElsewhere {
            name: "lsps".to_owned(),
            from: Some("Fork/lsps".to_owned()),
            repo: "Owner/lsps".to_owned(),
        };
        assert_eq!(
            error.to_string(),
            "the lsps marketplace is added from Fork/lsps, not Owner/lsps; \
             remove it to add it from Owner/lsps, and reinstall its plugins"
        );
    }

    #[test]
    fn words_unparsable_marketplaces() {
        let source = serde_json::from_str::<serde_json::Value>("{").unwrap_err();
        let error = Error::MarketplacesUnparsable { source };
        assert_eq!(error.to_string(), "couldn't read Claude's marketplaces");
    }

    #[test]
    fn words_a_marketplace_missing_after_adding_it() {
        let error = Error::MarketplaceMissingAfterAdd {
            name: "lsps".to_owned(),
        };
        assert_eq!(
            error.to_string(),
            "Claude doesn't list the lsps marketplace after adding it; check that its \
             manifest names it so"
        );
    }

    #[test]
    fn words_a_marketplace_left_after_removing_it() {
        let error = Error::MarketplaceLeftAfterRemove {
            name: "lsps".to_owned(),
        };
        assert_eq!(
            error.to_string(),
            "Claude still lists the lsps marketplace after removing it from user settings; \
             another scope may declare it"
        );
    }

    #[test]
    fn words_a_plugin_left_after_uninstalling_it() {
        let error = Error::PluginLeftAfterUninstall {
            plugin: "rust@lsps".to_owned(),
        };
        assert_eq!(
            error.to_string(),
            "Claude doesn't hold rust@lsps as declared after uninstalling it"
        );
    }
}
