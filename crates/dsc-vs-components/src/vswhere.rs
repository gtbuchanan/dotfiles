//! The installations `vswhere` reports, and the one an instance names.

use crate::error::Error;
use serde::Deserialize;
use std::collections::BTreeSet;

/// One Visual Studio installation, as `vswhere -include packages` reports it.
#[derive(Debug, PartialEq, Eq)]
pub struct Installation {
    /// The directory the installer's `--installPath` takes.
    pub path: String,
    pub product_id: String,
    pub channel_id: String,
    /// The IDs of its installed packages, components among them, lowercased.
    pub packages: BTreeSet<String>,
    /// False where an installer run stopped partway, leaving `packages`
    /// untrustworthy until a repair.
    pub complete: bool,
}

/// An installation as vswhere's JSON spells it, keeping only what's read.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Reported {
    installation_path: String,
    product_id: String,
    channel_id: String,
    #[serde(default)]
    packages: Vec<Package>,
    /* vswhere omits it from installations it lists without -all, which
     * are complete by definition. */
    #[serde(default = "dotfiles_dsc_resource::default_true")]
    is_complete: bool,
}

#[derive(Deserialize)]
struct Package {
    id: String,
}

/// The installations in the JSON `vswhere -format json -include packages`
/// prints.
///
/// # Errors
///
/// When the output isn't that JSON.
pub fn installations(output: &str) -> Result<Vec<Installation>, Error> {
    let reported: Vec<Reported> =
        serde_json::from_str(output).map_err(|error| Error::VswhereOutputUnreadable {
            error: error.to_string(),
        })?;
    Ok(reported
        .into_iter()
        .map(|reported| Installation {
            path: reported.installation_path,
            product_id: reported.product_id,
            channel_id: reported.channel_id,
            /* The installer matches IDs without regard to case. */
            packages: reported
                .packages
                .into_iter()
                .map(|package| package.id.to_lowercase())
                .collect(),
            complete: reported.is_complete,
        })
        .collect())
}

/// The one installation of `product_id` on `channel_id`, or `None` where
/// none is installed.
///
/// # Errors
///
/// When more than one matches, since nothing says which to change, or the
/// one that matches is incomplete, since its packages can't be trusted.
pub fn installation<'a>(
    all: &'a [Installation],
    product_id: &str,
    channel_id: &str,
) -> Result<Option<&'a Installation>, Error> {
    let mut matching = all.iter().filter(|installation| {
        installation.product_id.eq_ignore_ascii_case(product_id)
            && installation.channel_id.eq_ignore_ascii_case(channel_id)
    });
    match (matching.next(), matching.next()) {
        (Some(_), Some(_)) => Err(Error::Ambiguous {
            product: product_id.to_owned(),
            channel: channel_id.to_owned(),
        }),
        (Some(found), None) if !found.complete => Err(Error::Incomplete {
            path: found.path.clone(),
        }),
        (found, _) => Ok(found),
    }
}

#[cfg(test)]
mod tests {
    use super::{Installation, installation, installations};
    use crate::error::Error;
    use std::collections::BTreeSet;

    const COMMUNITY: &str = r#"[{
        "instanceId": "3f1c8a2b",
        "installationPath": "C:\\Program Files\\Microsoft Visual Studio\\18\\Community",
        "channelId": "VisualStudio.18.Release",
        "productId": "Microsoft.VisualStudio.Product.Community",
        "packages": [
            {"id": "Microsoft.VisualStudio.Component.VC.Tools.x86.x64", "version": "18.0.1", "type": "Component"},
            {"id": "Microsoft.VisualStudio.Workload.CoreEditor", "version": "18.0.1", "type": "Workload"}
        ]
    }]"#;

    fn install(product_id: &str, channel_id: &str) -> Installation {
        Installation {
            path: format!("C:\\VS\\{product_id}"),
            product_id: product_id.to_owned(),
            channel_id: channel_id.to_owned(),
            packages: BTreeSet::new(),
            complete: true,
        }
    }

    #[test]
    fn reads_an_installation_from_vswhere() {
        assert_eq!(
            installations(COMMUNITY).ok(),
            Some(vec![Installation {
                path: "C:\\Program Files\\Microsoft Visual Studio\\18\\Community".to_owned(),
                product_id: "Microsoft.VisualStudio.Product.Community".to_owned(),
                channel_id: "VisualStudio.18.Release".to_owned(),
                packages: [
                    "microsoft.visualstudio.component.vc.tools.x86.x64",
                    "microsoft.visualstudio.workload.coreeditor",
                ]
                .map(str::to_owned)
                .into(),
                complete: true,
            }])
        );
    }

    #[test]
    fn reads_an_incomplete_installation() {
        let output = r#"[{"installationPath": "C:\\VS", "channelId": "c", "productId": "p", "isComplete": false}]"#;
        assert_eq!(
            installations(output).map(|all| all[0].complete).ok(),
            Some(false)
        );
    }

    #[test]
    fn reads_an_installation_without_is_complete_as_complete() {
        let output = r#"[{"installationPath": "C:\\VS", "channelId": "c", "productId": "p"}]"#;
        assert_eq!(
            installations(output).map(|all| all[0].complete).ok(),
            Some(true)
        );
    }

    #[test]
    fn refuses_an_incomplete_installation_of_the_product_and_channel() {
        let all = [Installation {
            complete: false,
            ..install("p", "c")
        }];
        assert!(matches!(
            installation(&all, "p", "c"),
            Err(Error::Incomplete { path }) if path == "C:\\VS\\p"
        ));
    }

    #[test]
    fn reads_no_installations_from_an_empty_array() {
        assert_eq!(installations("[]").ok(), Some(Vec::new()));
    }

    #[test]
    fn reads_an_installation_without_packages() {
        let output = r#"[{"installationPath": "C:\\VS", "channelId": "c", "productId": "p"}]"#;
        assert_eq!(installations(output).map(|all| all.len()).ok(), Some(1));
    }

    #[test]
    fn refuses_output_that_is_not_json() {
        assert!(installations("Visual Studio Locator version 3.1.7").is_err());
    }

    #[test]
    fn picks_the_installation_of_the_product_and_channel() {
        let all = [
            install(
                "Microsoft.VisualStudio.Product.BuildTools",
                "VisualStudio.18.Release",
            ),
            install(
                "Microsoft.VisualStudio.Product.Community",
                "VisualStudio.18.Release",
            ),
        ];
        assert_eq!(
            (installation(
                &all,
                "Microsoft.VisualStudio.Product.Community",
                "VisualStudio.18.Release"
            ))
            .ok(),
            Some(Some(&all[1]))
        );
    }

    #[test]
    fn finds_no_installation_on_another_channel() {
        let all = [install(
            "Microsoft.VisualStudio.Product.Community",
            "VisualStudio.18.Preview",
        )];
        assert_eq!(
            (installation(
                &all,
                "Microsoft.VisualStudio.Product.Community",
                "VisualStudio.18.Release"
            ))
            .ok(),
            Some(None)
        );
    }

    #[test]
    fn refuses_two_installations_of_the_product_and_channel() {
        let all = [install("p", "c"), install("p", "c")];
        assert!(matches!(
            installation(&all, "p", "c"),
            Err(Error::Ambiguous { product, channel }) if product == "p" && channel == "c"
        ));
    }
}
