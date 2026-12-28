//! The decisions behind the `Dotfiles/MiseInstall` DSC resource, which keeps
//! every tool the global mise config pins installed. Reading mise's answer is
//! pure here; running `mise` reaches it through `effects::Effects`.

pub mod effects;
pub mod error;
pub mod event;
mod instance;
mod plan;
pub mod resource;

use error::Error;
use serde::Deserialize;
use std::collections::BTreeMap;

/// One version of a tool, as `mise ls --json` reports it. The rest of its
/// fields are left unread.
#[derive(Deserialize)]
struct Version {
    version: String,
    installed: bool,
}

/// The tools `mise ls --missing --json` lists, as `tool@version`, sorted by tool.
///
/// A version it reports installed is left out, whatever the flag asked for.
///
/// # Errors
///
/// When the output isn't the JSON `mise ls` prints.
pub fn missing_tools(output: &str) -> Result<Vec<String>, Error> {
    let tools: BTreeMap<String, Vec<Version>> =
        serde_json::from_str(output).map_err(|source| Error::ListingUnreadable { source })?;
    Ok(tools
        .into_iter()
        .flat_map(|(tool, versions)| {
            versions
                .into_iter()
                .filter(|version| !version.installed)
                .map(move |version| format!("{tool}@{}", version.version))
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::missing_tools;
    use crate::error::Error;

    /// One tool's entry, in the shape `mise ls --json` prints it.
    fn entry(version: &str, installed: bool) -> String {
        format!(
            r#"{{"version": "{version}", "requested_version": "{version}",
                "install_path": "/mise/installs/{version}",
                "source": {{"type": "mise.toml", "path": "/conf.d/tool.toml"}},
                "installed": {installed}, "active": false}}"#
        )
    }

    #[test]
    fn lists_nothing_when_nothing_is_missing() {
        assert_eq!(missing_tools("{}").ok(), Some(Vec::new()));
    }

    #[test]
    fn names_each_missing_tool_at_its_version() {
        let output = format!(
            r#"{{"ripgrep": [{}], "aqua:docker/buildx": [{}]}}"#,
            entry("16.0.0", false),
            entry("0.39.1", false)
        );

        assert_eq!(
            missing_tools(&output).ok(),
            Some(vec![
                "aqua:docker/buildx@0.39.1".to_owned(),
                "ripgrep@16.0.0".to_owned()
            ])
        );
    }

    #[test]
    fn names_every_missing_version_of_a_tool() {
        let output = format!(
            r#"{{"node": [{}, {}]}}"#,
            entry("22.1.0", false),
            entry("24.0.0", false)
        );

        assert_eq!(
            missing_tools(&output).ok(),
            Some(vec!["node@22.1.0".to_owned(), "node@24.0.0".to_owned()])
        );
    }

    #[test]
    fn leaves_out_a_version_reported_installed() {
        let output = format!(
            r#"{{"jq": [{}], "fzf": [{}]}}"#,
            entry("1.8.2", true),
            entry("0.76.0", false)
        );

        assert_eq!(
            missing_tools(&output).ok(),
            Some(vec!["fzf@0.76.0".to_owned()])
        );
    }

    #[test]
    fn rejects_output_that_isnt_mise_json() {
        assert!(matches!(
            missing_tools("mise ERROR no config"),
            Err(Error::ListingUnreadable { .. })
        ));
    }
}
