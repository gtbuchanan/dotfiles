//! One instance of the `Dotfiles.Windows/AppExecutionAlias` resource, as dsc
//! passes it and as it's reported back.

use crate::Found;
use dotfiles_dsc_resource::Exist;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schemars(title = "AppExecutionAlias")]
pub struct Instance {
    /// The alias's file name, such as wt.exe. Windows keeps every alias in
    /// `Microsoft\WindowsApps` under `%LOCALAPPDATA%`.
    #[schemars(regex(pattern = r#"^[^\\/:*?<>"|\u0000-\u001f]+$"#))]
    pub(crate) name: String,
    #[serde(rename = "_exist", default, skip_serializing_if = "Exist::is_true")]
    pub(crate) exist: Exist,
}

impl Instance {
    /// This instance reported as one that exists only where an alias does.
    pub(crate) fn report(&self, found: Found) -> Self {
        Self {
            name: self.name.clone(),
            exist: Exist(found == Found::Alias),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::Found;
    use crate::fixtures::{instance, reported};
    use serde_json::json;

    #[test]
    fn reports_an_alias_as_existing() {
        assert_eq!(
            reported(&instance(false).report(Found::Alias)),
            json!({"name": "wt.exe"})
        );
    }

    #[test]
    fn reports_something_else_at_the_path_as_no_alias() {
        assert_eq!(
            reported(&instance(true).report(Found::Other)),
            json!({"name": "wt.exe", "_exist": false})
        );
    }
}
