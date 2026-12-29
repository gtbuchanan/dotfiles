//! One instance of the `Dotfiles/MiseInstall` resource, as dsc passes it and
//! as it's reported back.

use dotfiles_dsc_resource::InDesiredState;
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
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub(crate) in_desired_state: Option<InDesiredState>,
}

impl Instance {
    /// The state to report: the pinned tools not installed, and with
    /// `tested`, whether that is none.
    pub(crate) fn report(missing: Vec<String>, tested: bool) -> Self {
        Self {
            in_desired_state: tested.then_some(InDesiredState(missing.is_empty())),
            missing: Some(missing),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Instance;
    use serde_json::json;

    #[test]
    fn reports_the_missing_pins_out_of_state_when_tested() {
        assert_eq!(
            serde_json::to_value(Instance::report(vec!["jq@1.8.2".to_owned()], true))
                .expect("JSON"),
            json!({"missing": ["jq@1.8.2"], "_inDesiredState": false})
        );
    }

    #[test]
    fn reports_no_pins_missing_in_state_when_tested() {
        assert_eq!(
            serde_json::to_value(Instance::report(Vec::new(), true)).expect("JSON"),
            json!({"missing": [], "_inDesiredState": true})
        );
    }

    #[test]
    fn reports_no_desired_state_untested() {
        assert_eq!(
            serde_json::to_value(Instance::report(Vec::new(), false)).expect("JSON"),
            json!({"missing": []})
        );
    }
}
