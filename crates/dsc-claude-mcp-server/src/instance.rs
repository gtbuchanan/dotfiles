//! One instance of the `Dotfiles/ClaudeMcpServer` resource, as dsc passes it
//! and as it's reported back.

use crate::error::Error;
use crate::{Desired, Server};
use serde::{Deserialize, Serialize};

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Instance {
    /// The name Claude registers the server under.
    pub(crate) name: String,
    /// The definition `claude mcp add-json` takes. Reported as Claude holds
    /// it now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) server: Option<Server>,
    /// Whether the server is kept registered. Reported false while it isn't.
    #[serde(
        rename = "_exist",
        default = "dotfiles_dsc_resource::default_true",
        skip_serializing_if = "dotfiles_dsc_resource::is_true"
    )]
    pub(crate) exist: bool,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub(crate) in_desired_state: Option<bool>,
}

impl Instance {
    /// What this instance asks for.
    ///
    /// # Errors
    ///
    /// When it keeps a server registered without defining it.
    pub(crate) fn desired(&self) -> Result<Desired, Error> {
        match (&self.server, self.exist) {
            (Some(server), true) => Ok(Desired::Present(server.clone())),
            (None, true) => Err(Error::NoDefinition),
            (_, false) => Ok(Desired::Absent),
        }
    }

    /// This instance as Claude holds it now.
    pub(crate) fn report(&self, held: Option<Server>, in_desired_state: Option<bool>) -> Self {
        Self {
            name: self.name.clone(),
            exist: held.is_some(),
            server: held,
            in_desired_state,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Instance;
    use crate::Desired;
    use crate::error::Error;
    use crate::fixtures::server;
    use serde_json::json;

    fn instance(value: serde_json::Value) -> Instance {
        serde_json::from_value(value).expect("an instance")
    }

    #[test]
    fn desires_a_defined_server_present() {
        let definition = json!({"type": "http", "url": "https://x"});
        assert_eq!(
            instance(json!({"name": "docs", "server": definition}))
                .desired()
                .ok(),
            Some(Desired::Present(server(definition)))
        );
    }

    #[test]
    fn refuses_a_server_kept_without_a_definition() {
        assert!(matches!(
            instance(json!({"name": "docs"})).desired(),
            Err(Error::NoDefinition)
        ));
    }

    #[test]
    fn desires_an_unkept_server_absent_whatever_it_defines() {
        let declared = json!({"name": "docs", "server": {"url": "https://x"}, "_exist": false});
        assert_eq!(instance(declared).desired().ok(), Some(Desired::Absent));
    }

    #[test]
    fn reports_a_held_server_as_claude_holds_it() {
        let declared = instance(json!({"name": "docs", "server": {"url": "https://new"}}));
        let held = server(json!({"url": "https://old", "args": []}));
        assert_eq!(
            serde_json::to_value(declared.report(Some(held), Some(false))).expect("JSON"),
            json!({
                "name": "docs",
                "server": {"url": "https://old", "args": []},
                "_inDesiredState": false,
            })
        );
    }

    #[test]
    fn reports_an_unheld_server_as_not_existing() {
        let declared = instance(json!({"name": "docs", "server": {"url": "https://x"}}));
        assert_eq!(
            serde_json::to_value(declared.report(None, None)).expect("JSON"),
            json!({"name": "docs", "_exist": false})
        );
    }
}
