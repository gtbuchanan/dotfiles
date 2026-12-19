//! A plugin, as `claude plugin list --json` reports it.

use serde::Deserialize;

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
pub fn installed(listing: &str, plugin: &str) -> Result<bool, String> {
    let listed: Vec<Listed> = serde_json::from_str(listing)
        .map_err(|error| format!("couldn't read Claude's plugins: {error}"))?;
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
    use super::{commands, installed};

    const LISTING: &str = r#"[
      {"id": "coderabbit@official", "version": "1.1.0", "scope": "user", "enabled": true},
      {"id": "vtsls@lsps", "version": "0.1.0", "scope": "project", "enabled": true}
    ]"#;

    fn strings(args: &[&str]) -> Vec<String> {
        args.iter().map(|&arg| arg.to_owned()).collect()
    }

    #[test]
    fn finds_a_plugin_installed_at_user_scope() {
        assert_eq!(installed(LISTING, "coderabbit@official"), Ok(true));
    }

    #[test]
    fn ignores_a_plugin_installed_at_another_scope() {
        assert_eq!(installed(LISTING, "vtsls@lsps"), Ok(false));
    }

    #[test]
    fn finds_no_plugin_not_listed() {
        assert_eq!(installed(LISTING, "other@official"), Ok(false));
    }

    #[test]
    fn refuses_a_listing_that_is_not_json() {
        assert!(installed("[", "coderabbit@official").is_err());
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
