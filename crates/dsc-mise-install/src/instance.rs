//! One instance of the `Dotfiles/MiseInstall` resource, as dsc passes it and
//! as it's reported back.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// One instance of the resource, as dsc passes it and as it's reported back.
/// It has nothing to ask for: the pins are the global mise config's.
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schemars(title = "MiseInstall")]
pub struct Instance {
    /// Each pinned tool not installed now, as tool@version, so a set that
    /// installs one shows as a change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("readOnly" = true))]
    pub(crate) missing: Option<Vec<String>>,
}

impl Instance {
    /// The state to report: the pinned tools not installed.
    pub(crate) fn report(missing: Vec<String>) -> Self {
        Self {
            missing: Some(missing),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Instance;
    use serde_json::json;

    #[test]
    fn reports_the_missing_pins() {
        assert_eq!(
            serde_json::to_value(Instance::report(vec!["jq@1.8.2".to_owned()])).expect("JSON"),
            json!({"missing": ["jq@1.8.2"]})
        );
    }
}
