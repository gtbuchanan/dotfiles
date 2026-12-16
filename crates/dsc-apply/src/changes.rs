//! What a `dsc config set` run changed, read from its JSON output.

use serde::Deserialize;

#[derive(Deserialize)]
struct Output {
    results: Vec<Resource>,
}

#[derive(Deserialize)]
struct Resource {
    name: String,
    result: SetResult,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SetResult {
    /* dsc writes null, not an empty list, for a resource that didn't change. */
    #[serde(default)]
    changed_properties: Option<Vec<String>>,
}

/// A resource a `dsc config set` run changed, with the properties that moved.
#[derive(Debug, PartialEq, Eq)]
pub struct Change {
    pub name: String,
    pub properties: Vec<String>,
}

/// The resources that changed, from `dsc config set`'s JSON output, in the
/// order `dsc` ran them. A resource already in its desired state reports no
/// changed properties and is left out.
///
/// # Errors
///
/// When `output` isn't the JSON `dsc config set` writes.
pub fn changes(output: &str) -> Result<Vec<Change>, serde_json::Error> {
    let output: Output = serde_json::from_str(output)?;
    Ok(output
        .results
        .into_iter()
        .filter_map(|resource| {
            let properties = resource.result.changed_properties.unwrap_or_default();
            (!properties.is_empty()).then_some(Change {
                name: resource.name,
                properties,
            })
        })
        .collect())
}

/// `dsc config set` output for resources named `name`, each with the
/// changed properties listed beside it. A resource with none gets `null`, as
/// `dsc` writes it, not an empty list.
#[cfg(test)]
pub(crate) fn output(resources: &[(&str, &[&str])]) -> String {
    let results: Vec<_> = resources
        .iter()
        .map(|(name, changed)| {
            let changed = if changed.is_empty() {
                serde_json::Value::Null
            } else {
                serde_json::json!(changed)
            };
            serde_json::json!({
                "name": name,
                "type": "Microsoft.Filesystem.File/Content",
                "result": {
                    "beforeState": {},
                    "afterState": {},
                    "changedProperties": changed,
                },
            })
        })
        .collect();
    serde_json::json!({ "results": results, "messages": [], "hadErrors": false }).to_string()
}

#[cfg(test)]
mod tests {
    use super::{Change, changes, output};

    #[test]
    fn reports_each_changed_resource_with_its_properties() {
        let output = output(&[
            ("keys", &["content", "_exist"]),
            ("acl", &["accessControlList"]),
        ]);

        assert_eq!(
            changes(&output).unwrap(),
            [
                Change {
                    name: "keys".into(),
                    properties: vec!["content".into(), "_exist".into()]
                },
                Change {
                    name: "acl".into(),
                    properties: vec!["accessControlList".into()]
                },
            ]
        );
    }

    #[test]
    fn leaves_out_a_resource_already_in_its_desired_state() {
        let output = output(&[("keys", &[]), ("acl", &["accessControlList"])]);

        assert_eq!(
            changes(&output).unwrap(),
            [Change {
                name: "acl".into(),
                properties: vec!["accessControlList".into()]
            }]
        );
    }

    #[test]
    fn rejects_output_that_is_not_json() {
        assert!(changes("dsc: error").is_err());
    }
}
