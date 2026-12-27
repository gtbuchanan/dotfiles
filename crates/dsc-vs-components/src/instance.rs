//! One instance of the `Dotfiles.Windows/VSComponents` resource, as dsc
//! passes it and as it's reported back.

use crate::Unsettled;
use serde::{Deserialize, Serialize};

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Instance {
    /// The installation's product, such as
    /// `Microsoft.VisualStudio.Product.Community`.
    pub(crate) product_id: String,
    /// The channel it installs from, such as `VisualStudio.18.Release`.
    pub(crate) channel_id: String,
    /// The component IDs to keep installed, or uninstalled.
    pub(crate) components: Vec<String>,
    /// Whether the components are kept installed or uninstalled. Reported
    /// false once none of an absent instance's components are installed.
    #[serde(
        rename = "_exist",
        default = "dotfiles_dsc_resource::default_true",
        skip_serializing_if = "dotfiles_dsc_resource::is_true"
    )]
    pub(crate) exist: bool,
    /// Reported, never asked for: the components not installed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) missing: Option<Vec<String>>,
    /// Reported, never asked for: the absent components installed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) present: Option<Vec<String>>,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub(crate) in_desired_state: Option<bool>,
}

impl Instance {
    /// This instance as the installation holds it now, given how far it is
    /// from settled.
    pub(crate) fn report(&self, unsettled: &Unsettled, in_desired_state: Option<bool>) -> Self {
        let (missing, present) = match unsettled {
            Unsettled::Missing(ids) => (Some(ids.clone()), None),
            Unsettled::Present(ids) => (None, Some(ids.clone())),
        };
        Self {
            product_id: self.product_id.clone(),
            channel_id: self.channel_id.clone(),
            components: self.components.clone(),
            exist: unsettled.exist(),
            missing,
            present,
            in_desired_state,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::Unsettled;
    use crate::fixtures::{CHANNEL, PRODUCT, VC, reported, wanting};
    use serde_json::json;

    #[test]
    fn reports_missing_components() {
        let instance = wanting(&[VC], true);
        assert_eq!(
            reported(&instance.report(&Unsettled::Missing(vec![VC.to_owned()]), None)),
            json!({
                "productId": PRODUCT,
                "channelId": CHANNEL,
                "components": [VC],
                "missing": [VC],
            })
        );
    }

    #[test]
    fn reports_present_absent_components() {
        let instance = wanting(&[VC], false);
        assert_eq!(
            reported(&instance.report(&Unsettled::Present(vec![VC.to_owned()]), None)),
            json!({
                "productId": PRODUCT,
                "channelId": CHANNEL,
                "components": [VC],
                "present": [VC],
            })
        );
    }

    #[test]
    fn reports_absent_components_none_of_which_is_installed_as_not_existing() {
        let instance = wanting(&[VC], false);
        let report = reported(&instance.report(&Unsettled::Present(Vec::new()), None));
        assert_eq!(report["_exist"], json!(false));
    }

    #[test]
    fn reports_whether_the_installation_is_in_its_desired_state() {
        let instance = wanting(&[VC], true);
        let report = reported(&instance.report(&Unsettled::Missing(Vec::new()), Some(true)));
        assert_eq!(report["_inDesiredState"], json!(true));
    }
}
