//! A plugin, as Claude's plugin store records it or `claude plugin list
//! --json` reports it.

use crate::error::Error;
use crate::store::Recorded;
use serde::Deserialize;
use std::collections::HashMap;

/// The `installed_plugins.json` format version this module reads.
const STORE_VERSION: u64 = 2;

/// `installed_plugins.json`: each plugin's installs, one per scope.
#[derive(Deserialize)]
struct Store {
    version: u64,
    plugins: HashMap<String, Vec<Install>>,
}

/// One install of a plugin.
#[derive(Deserialize)]
struct Install {
    scope: String,
}

/// Whether `plugin`, as `name@marketplace`, is installed at user scope, from
/// the contents of `installed_plugins.json` in Claude's plugin store. A
/// missing file (`None`), one that isn't JSON, or one in another format
/// version is `Recorded::Unreadable`.
#[must_use]
pub fn recorded(contents: Option<&str>, plugin: &str) -> Recorded<bool> {
    match contents.map(serde_json::from_str::<Store>) {
        Some(Ok(store)) if store.version == STORE_VERSION => Recorded::Read(
            store
                .plugins
                .get(plugin)
                .is_some_and(|installs| installs.iter().any(|install| install.scope == "user")),
        ),
        _ => Recorded::Unreadable,
    }
}

/// One entry of the listing.
#[derive(Deserialize)]
struct Listed {
    id: String,
    scope: String,
}

/// Whether `plugin`, as `name@marketplace`, is installed at user scope,
/// from the output of `claude plugin list --json`.
///
/// # Errors
///
/// When the listing isn't a JSON array of plugins.
pub fn installed(listing: &str, plugin: &str) -> Result<bool, Error> {
    let listed: Vec<Listed> =
        serde_json::from_str(listing).map_err(|source| Error::PluginsUnparsable { source })?;
    Ok(listed
        .iter()
        .any(|entry| entry.id == plugin && entry.scope == "user"))
}

/// The `claude` argument lists that install `plugin` at user scope when it
/// should `exist`, or uninstall it when it shouldn't.
#[must_use]
pub fn commands(plugin: &str, exist: bool, installed: bool) -> Vec<Vec<String>> {
    let verb = match (exist, installed) {
        (true, false) => "install",
        (false, true) => "uninstall",
        _ => return Vec::new(),
    };
    vec![
        ["plugin", verb, "--scope", "user", plugin]
            .map(str::to_owned)
            .to_vec(),
    ]
}

#[cfg(test)]
mod tests {
    use super::{commands, installed, recorded};
    use crate::error::Error;
    use crate::store::Recorded;

    const STORE: &str = r#"{
      "version": 2,
      "plugins": {
        "coderabbit@official": [
          {"scope": "user", "installPath": "/c/coderabbit", "version": "1.1.0"}
        ],
        "vtsls@lsps": [
          {"scope": "project", "projectPath": "/src/app", "installPath": "/c/vtsls"}
        ]
      }
    }"#;

    #[test]
    fn reads_a_plugin_recorded_at_user_scope_as_installed() {
        assert_eq!(
            recorded(Some(STORE), "coderabbit@official"),
            Recorded::Read(true)
        );
    }

    #[test]
    fn reads_a_plugin_recorded_only_at_another_scope_as_not_installed() {
        assert_eq!(recorded(Some(STORE), "vtsls@lsps"), Recorded::Read(false));
    }

    #[test]
    fn reads_a_plugin_not_recorded_as_not_installed() {
        assert_eq!(
            recorded(Some(STORE), "other@official"),
            Recorded::Read(false)
        );
    }

    #[test]
    fn cannot_read_a_missing_store() {
        assert_eq!(recorded(None, "coderabbit@official"), Recorded::Unreadable);
    }

    #[test]
    fn cannot_read_a_store_that_is_not_json() {
        assert_eq!(
            recorded(Some("{"), "coderabbit@official"),
            Recorded::Unreadable
        );
    }

    /* A later format may record the same plugin differently, so reading it
     * with this one's rules could report it missing. */
    #[test]
    fn cannot_read_a_store_in_another_format_version() {
        let store = STORE.replace(r#""version": 2"#, r#""version": 3"#);
        assert_eq!(
            recorded(Some(&store), "coderabbit@official"),
            Recorded::Unreadable
        );
    }

    const LISTING: &str = r#"[
      {"id": "coderabbit@official", "version": "1.1.0", "scope": "user", "enabled": true},
      {"id": "vtsls@lsps", "version": "0.1.0", "scope": "project", "enabled": true}
    ]"#;

    fn strings(args: &[&str]) -> Vec<String> {
        args.iter().map(|&arg| arg.to_owned()).collect()
    }

    #[test]
    fn finds_a_plugin_installed_at_user_scope() {
        assert_eq!(installed(LISTING, "coderabbit@official").ok(), Some(true));
    }

    #[test]
    fn ignores_a_plugin_installed_at_another_scope() {
        assert_eq!(installed(LISTING, "vtsls@lsps").ok(), Some(false));
    }

    #[test]
    fn finds_no_plugin_not_listed() {
        assert_eq!(installed(LISTING, "other@official").ok(), Some(false));
    }

    #[test]
    fn refuses_a_listing_that_is_not_json() {
        assert!(matches!(
            installed("[", "coderabbit@official"),
            Err(Error::PluginsUnparsable { .. })
        ));
    }

    #[test]
    fn installs_a_plugin_not_installed() {
        assert_eq!(
            commands("vtsls@lsps", true, false),
            vec![strings(&[
                "plugin",
                "install",
                "--scope",
                "user",
                "vtsls@lsps"
            ])]
        );
    }

    #[test]
    fn uninstalls_an_absent_plugin_that_is_installed() {
        assert_eq!(
            commands("vtsls@lsps", false, true),
            vec![strings(&[
                "plugin",
                "uninstall",
                "--scope",
                "user",
                "vtsls@lsps"
            ])]
        );
    }

    #[test]
    fn runs_nothing_for_an_installed_plugin() {
        assert_eq!(
            commands("vtsls@lsps", true, true),
            Vec::<Vec<String>>::new()
        );
    }

    #[test]
    fn runs_nothing_for_an_absent_plugin_not_installed() {
        assert_eq!(
            commands("vtsls@lsps", false, false),
            Vec::<Vec<String>>::new()
        );
    }
}
