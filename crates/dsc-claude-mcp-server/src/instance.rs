//! One instance of the `Dotfiles/ClaudeMcpServer` resource, as dsc passes it
//! and as it's reported back.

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
    pub(crate) fn desired(&self) -> Result<Desired, String> {
        match (&self.server, self.exist) {
            (Some(server), true) => Ok(Desired::Present(server.clone())),
            (None, true) => Err("a server to keep registered needs its definition".to_owned()),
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
