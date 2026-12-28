//! The decisions behind the `Dotfiles/ClaudeMcpServer` DSC resource, which
//! keeps one of Claude Code's user-scope MCP servers registered as declared,
//! or unregistered. Reading Claude's config file and running `claude`
//! reaches it through `effects::Effects`.

pub mod effects;
pub mod error;
#[cfg(test)]
mod fixtures;
mod instance;
mod plan;
pub mod resource;

use crate::error::Error;
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

/// A server's definition, as Claude keeps it under `mcpServers`.
pub type Server = Map<String, Value>;

/// What an instance asks for.
#[derive(Debug, PartialEq, Eq)]
pub enum Desired {
    /// Registered with at least these keys, each at this value.
    Present(Server),
    /// Not registered.
    Absent,
}

/// The file Claude keeps its user-scope servers in: `.claude.json` in
/// `CLAUDE_CONFIG_DIR` where that's set, else in the home directory.
#[must_use]
pub fn config_file(config_dir: Option<&Path>, home: &Path) -> PathBuf {
    config_dir.unwrap_or(home).join(".claude.json")
}

/// The server Claude holds under `name`, from the contents of its config
/// file, or `None` when the file doesn't exist.
///
/// # Errors
///
/// When the contents aren't JSON.
pub fn stored(contents: Option<&str>, name: &str) -> Result<Option<Server>, Error> {
    let Some(contents) = contents else {
        return Ok(None);
    };
    let mut config: Value =
        serde_json::from_str(contents).map_err(|source| Error::ConfigUnparsable { source })?;
    Ok(
        match config
            .get_mut("mcpServers")
            .and_then(|servers| servers.get_mut(name))
        {
            Some(Value::Object(server)) => Some(std::mem::take(server)),
            _ => None,
        },
    )
}

/// Whether `stored` is what `desired` asks for. A present server is current
/// when it holds every key `desired` names at the same value; keys Claude
/// adds itself, such as an empty `args`, don't count against it.
#[must_use]
pub fn settled(desired: &Desired, stored: Option<&Server>) -> bool {
    match (desired, stored) {
        (Desired::Present(wanted), Some(held)) => wanted
            .iter()
            .all(|(key, value)| held.get(key) == Some(value)),
        (Desired::Present(_), None) | (Desired::Absent, Some(_)) => false,
        (Desired::Absent, None) => true,
    }
}

/// The `claude` argument lists that bring `stored` to `desired`, in order:
/// none when it's settled, a `mcp remove` for a server registered now, and a
/// `mcp add-json` for a server that should be.
#[must_use]
pub fn commands(name: &str, desired: &Desired, stored: Option<&Server>) -> Vec<Vec<String>> {
    if settled(desired, stored) {
        return Vec::new();
    }
    let user = |verb: &str| {
        ["mcp", verb, "--scope", "user", name]
            .map(str::to_owned)
            .to_vec()
    };
    let remove = stored.map(|_| user("remove"));
    let add = match desired {
        Desired::Present(server) => Some(
            user("add-json")
                .into_iter()
                .chain([Value::Object(server.clone()).to_string()])
                .collect(),
        ),
        Desired::Absent => None,
    };
    remove.into_iter().chain(add).collect()
}

#[cfg(test)]
mod tests {
    use super::{Desired, commands, config_file, settled, stored};
    use crate::error::Error;
    use crate::fixtures::server;
    use serde_json::json;
    use std::path::{Path, PathBuf};

    fn strings(args: &[&str]) -> Vec<String> {
        args.iter().map(|&arg| arg.to_owned()).collect()
    }

    #[test]
    fn reads_the_config_from_home_by_default() {
        assert_eq!(
            config_file(None, Path::new("/home/me")),
            PathBuf::from("/home/me/.claude.json")
        );
    }

    #[test]
    fn reads_the_config_from_claude_config_dir_when_set() {
        assert_eq!(
            config_file(Some(Path::new("/conf")), Path::new("/home/me")),
            PathBuf::from("/conf/.claude.json")
        );
    }

    #[test]
    fn finds_no_server_without_a_config_file() {
        assert_eq!(stored(None, "docs").ok(), Some(None));
    }

    #[test]
    fn finds_no_server_in_a_config_without_mcp_servers() {
        assert_eq!(
            stored(Some(r#"{"numStartups":3}"#), "docs").ok(),
            Some(None)
        );
    }

    #[test]
    fn finds_no_server_under_another_name() {
        let config = r#"{"mcpServers":{"other":{"type":"http","url":"https://x"}}}"#;
        assert_eq!(stored(Some(config), "docs").ok(), Some(None));
    }

    #[test]
    fn finds_the_server_stored_under_its_name() {
        let config = r#"{"mcpServers":{"docs":{"type":"http","url":"https://x"}}}"#;
        assert_eq!(
            stored(Some(config), "docs").ok(),
            Some(Some(server(json!({"type": "http", "url": "https://x"}))))
        );
    }

    #[test]
    fn refuses_a_config_that_is_not_json() {
        assert!(matches!(
            stored(Some("{"), "docs"),
            Err(Error::ConfigUnparsable { .. })
        ));
    }

    #[test]
    fn settles_a_present_server_holding_every_declared_key() {
        let held = server(json!({"type": "stdio", "command": "ro", "args": [], "env": {}}));
        let desired = Desired::Present(server(json!({"type": "stdio", "command": "ro"})));
        assert!(settled(&desired, Some(&held)));
    }

    #[test]
    fn unsettles_a_present_server_with_a_declared_key_at_another_value() {
        let held = server(json!({"type": "http", "url": "https://old"}));
        let desired = Desired::Present(server(json!({"type": "http", "url": "https://new"})));
        assert!(!settled(&desired, Some(&held)));
    }

    #[test]
    fn unsettles_a_present_server_missing_a_declared_key() {
        let held = server(json!({"type": "stdio", "command": "ro"}));
        let desired = Desired::Present(server(json!({"command": "ro", "args": ["-v"]})));
        assert!(!settled(&desired, Some(&held)));
    }

    #[test]
    fn unsettles_a_present_server_not_registered() {
        let desired = Desired::Present(server(json!({"type": "http", "url": "https://x"})));
        assert!(!settled(&desired, None));
    }

    #[test]
    fn settles_an_absent_server_not_registered() {
        assert!(settled(&Desired::Absent, None));
    }

    #[test]
    fn unsettles_an_absent_server_registered() {
        let held = server(json!({"type": "http", "url": "https://x"}));
        assert!(!settled(&Desired::Absent, Some(&held)));
    }

    #[test]
    fn runs_nothing_for_a_settled_server() {
        let held = server(json!({"type": "http", "url": "https://x"}));
        let desired = Desired::Present(held.clone());
        assert_eq!(
            commands("docs", &desired, Some(&held)),
            Vec::<Vec<String>>::new()
        );
    }

    #[test]
    fn adds_a_server_not_registered() {
        let desired = Desired::Present(server(json!({"type": "http", "url": "https://x"})));
        assert_eq!(
            commands("docs", &desired, None),
            [strings(&[
                "mcp",
                "add-json",
                "--scope",
                "user",
                "docs",
                r#"{"type":"http","url":"https://x"}"#,
            ])]
        );
    }

    #[test]
    fn replaces_a_server_registered_otherwise() {
        let held = server(json!({"type": "http", "url": "https://old"}));
        let desired = Desired::Present(server(json!({"type": "http", "url": "https://new"})));
        assert_eq!(
            commands("docs", &desired, Some(&held)),
            [
                strings(&["mcp", "remove", "--scope", "user", "docs"]),
                strings(&[
                    "mcp",
                    "add-json",
                    "--scope",
                    "user",
                    "docs",
                    r#"{"type":"http","url":"https://new"}"#,
                ]),
            ]
        );
    }

    #[test]
    fn removes_an_absent_server_registered() {
        let held = server(json!({"type": "http", "url": "https://x"}));
        assert_eq!(
            commands("docs", &Desired::Absent, Some(&held)),
            [strings(&["mcp", "remove", "--scope", "user", "docs"])]
        );
    }
}
