//! The wording of `Error`, which both resources' binaries report to dsc.

use crate::error::Error;

/// `error` as the line dsc shows.
#[must_use]
pub fn render_error(error: &Error) -> String {
    match error {
        Error::ClaudeMissing { source } => format!("couldn't find claude: {source}"),
        Error::ClaudeUnrunnable { source } => format!("couldn't run claude: {source}"),
        Error::ClaudeFailed { args, printed } => {
            format!("claude {} failed: {printed}", args.join(" "))
        }
        Error::MarketplacesUnparsable { source } => {
            format!("couldn't read Claude's marketplaces: {source}")
        }
        Error::PluginsUnparsable { source } => format!("couldn't read Claude's plugins: {source}"),
        Error::NoRepo => "a marketplace to keep added needs its repo".to_owned(),
        Error::MarketplaceFromElsewhere { name, from, repo } => format!(
            "the {name} marketplace is added from {}, not {repo}; remove it to add it from \
             {repo}, and reinstall its plugins",
            from.as_deref().unwrap_or("a source other than GitHub")
        ),
        Error::MarketplaceMissingAfterAdd { name } => format!(
            "Claude doesn't list the {name} marketplace after adding it; check that its \
             manifest names it so"
        ),
        Error::MarketplaceLeftAfterRemove { name } => format!(
            "Claude still lists the {name} marketplace after removing it from user settings; \
             another scope may declare it"
        ),
        Error::PluginMissingAfterInstall { plugin } => {
            format!("Claude doesn't hold {plugin} as declared after installing it")
        }
        Error::PluginLeftAfterUninstall { plugin } => {
            format!("Claude doesn't hold {plugin} as declared after uninstalling it")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::render_error;
    use crate::error::Error;

    #[test]
    fn words_a_failed_run_with_its_arguments() {
        let error = Error::ClaudeFailed {
            args: vec!["plugin".to_owned(), "list".to_owned()],
            printed: "not logged in".to_owned(),
        };
        assert_eq!(
            render_error(&error),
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
            render_error(&error),
            "the lsps marketplace is added from a source other than GitHub, not Owner/lsps; \
             remove it to add it from Owner/lsps, and reinstall its plugins"
        );
    }
}
