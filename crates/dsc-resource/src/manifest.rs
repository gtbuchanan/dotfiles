//! The resource manifest dsc discovers a resource by, generated from the
//! resource itself so its schema can't drift from the instance it describes.

use crate::{InDesiredState, Resource};
use schemars::generate::SchemaSettings;
use schemars::transform::RecursiveTransform;
use schemars::{JsonSchema, Schema};
use serde_json::{Value, json};

/// The manifest of the resource `R`, whose binary is `executable` at
/// `version`.
///
/// `test` and `set` return the state alone because that is all `run`
/// prints.
#[must_use]
pub fn manifest<R: Resource>(executable: &str, version: &str) -> Value {
    let operation = |name: &str| {
        json!({
            "args": [name, {"jsonInputArg": "--input", "mandatory": true}],
            "executable": executable,
        })
    };
    let mut test = operation("test");
    test["return"] = json!("state");
    let mut set = operation("set");
    set["handlesExist"] = json!(R::HANDLES_EXIST);
    set["implementsPretest"] = json!(R::IMPLEMENTS_PRETEST);
    set["return"] = json!("state");
    json!({
        "$schema": "https://aka.ms/dsc/schemas/v3/bundled/resource/manifest.json",
        "description": R::DESCRIPTION,
        "exitCodes": {"0": "Success", "1": "Error"},
        "get": operation("get"),
        "schema": {"embedded": instance_schema::<R::Instance>()},
        "set": set,
        "test": test,
        "type": R::TYPE,
        "version": version,
    })
}

/// The schema of `T`, without the doc comment that describes the Rust type
/// rather than the resource, with each description unwrapped, and with each
/// optional property typed as its value: an instance leaves a property out
/// rather than passing null. It adds `_inDesiredState`, which `run` reports
/// from `test` and DSC requires of a resource that implements it.
fn instance_schema<T: JsonSchema>() -> Schema {
    let mut generator = SchemaSettings::draft2020_12()
        .with_transform(RecursiveTransform(unwrap_description))
        .with_transform(RecursiveTransform(drop_null_type))
        .into_generator();
    /* Generated first so its bundled schema is among the definitions the
     * root schema takes. */
    let in_desired_state = generator.subschema_for::<InDesiredState>();
    let mut schema = generator.into_root_schema_for::<T>();
    schema.remove("description");
    if let Some(Value::Object(properties)) = schema.get_mut("properties") {
        properties.insert("_inDesiredState".to_owned(), in_desired_state.to_value());
    }
    schema
}

/// Joins the lines a doc comment was wrapped at, which schemars keeps, so a
/// description reads as the paragraphs its comment wrote.
fn unwrap_description(schema: &mut Schema) {
    let Some(Value::String(description)) = schema.get_mut("description") else {
        return;
    };
    *description = description
        .split("\n\n")
        .map(|paragraph| paragraph.split('\n').collect::<Vec<_>>().join(" "))
        .collect::<Vec<_>>()
        .join("\n\n");
}

/// Drops the null schemars gives an `Option` beside its value: from a
/// `type` such as `["string", "null"]`, or as an `anyOf` member beside a
/// `$ref`. A schema with an `$id` is DSC's, bundled as DSC publishes it, and
/// keeps its type.
fn drop_null_type(schema: &mut Schema) {
    if schema.get("$id").is_some() {
        return;
    }
    if let Some(Value::Array(types)) = schema.get_mut("type") {
        types.retain(|name| name != "null");
        if let [only] = types.as_slice() {
            let only = only.clone();
            schema.insert("type".to_owned(), only);
        }
    }
    if let Some(Value::Array(members)) = schema.get_mut("anyOf") {
        members.retain(|member| *member != json!({"type": "null"}));
        if let [Value::Object(only)] = members.as_slice() {
            let only = only.clone();
            schema.remove("anyOf");
            for (key, value) in only {
                schema.insert(key, value);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::manifest;
    use crate::{Exist, Resource, Tested};
    use schemars::JsonSchema;
    use serde::{Deserialize, Serialize};
    use serde_json::{Value, json};

    /// One thing, by name.
    #[derive(Deserialize, Serialize, JsonSchema)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    #[schemars(title = "Thing")]
    struct Instance {
        /// The thing's name.
        name: String,
        /// A note kept with the thing, wrapped
        /// across lines.
        ///
        /// Its second paragraph.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        note: Option<String>,
        /// Whether the thing should exist.
        #[serde(rename = "_exist", default)]
        exist: Exist,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        shade: Option<Shade>,
    }

    /// A shade, which schemars refers to under `$defs`.
    #[derive(Deserialize, Serialize, JsonSchema)]
    #[serde(rename_all = "camelCase")]
    enum Shade {
        Light,
        Dark,
    }

    struct Things;

    impl Resource for Things {
        type Instance = Instance;
        type Error = ();

        const TYPE: &'static str = "Test/Thing";
        const DESCRIPTION: &'static str = "One thing, by name.";
        const HANDLES_EXIST: bool = true;
        const IMPLEMENTS_PRETEST: bool = false;

        fn get(&self, _: &Instance) -> Result<Instance, ()> {
            Err(())
        }

        fn test(&self, _: &Instance) -> Result<Tested<Instance>, ()> {
            Err(())
        }

        fn set(&self, _: &Instance) -> Result<Instance, ()> {
            Err(())
        }
    }

    fn things() -> Value {
        manifest::<Things>("dsc-thing", "1.2.3")
    }

    fn property(name: &str) -> Value {
        things()["schema"]["embedded"]["properties"][name].clone()
    }

    #[test]
    fn declares_the_manifest_schema() {
        assert_eq!(
            things()["$schema"],
            "https://aka.ms/dsc/schemas/v3/bundled/resource/manifest.json"
        );
    }

    #[test]
    fn states_the_resources_type() {
        assert_eq!(things()["type"], "Test/Thing");
    }

    #[test]
    fn states_the_resources_description() {
        assert_eq!(things()["description"], "One thing, by name.");
    }

    #[test]
    fn reports_the_version_it_is_given() {
        assert_eq!(things()["version"], "1.2.3");
    }

    #[test]
    fn runs_each_operation_with_the_instance_in_its_input_argument() {
        let manifest = things();
        for operation in ["get", "test", "set"] {
            assert_eq!(
                manifest[operation]["args"],
                json!([operation, {"jsonInputArg": "--input", "mandatory": true}]),
                "{operation}"
            );
        }
    }

    #[test]
    fn runs_each_operation_through_the_executable() {
        let manifest = things();
        for operation in ["get", "test", "set"] {
            assert_eq!(
                manifest[operation]["executable"], "dsc-thing",
                "{operation}"
            );
        }
    }

    #[test]
    fn has_test_and_set_return_the_state() {
        let manifest = things();
        assert_eq!(
            (&manifest["test"]["return"], &manifest["set"]["return"]),
            (&json!("state"), &json!("state"))
        );
    }

    #[test]
    fn says_whether_set_handles_exist() {
        assert_eq!(things()["set"]["handlesExist"], true);
    }

    #[test]
    fn says_whether_set_implements_pretest() {
        assert_eq!(things()["set"]["implementsPretest"], false);
    }

    #[test]
    fn maps_exit_codes_to_success_and_error() {
        assert_eq!(things()["exitCodes"], json!({"0": "Success", "1": "Error"}));
    }

    #[test]
    fn embeds_the_instances_schema_under_its_title() {
        assert_eq!(things()["schema"]["embedded"]["title"], "Thing");
    }

    #[test]
    fn describes_a_property_by_its_doc_comment() {
        assert_eq!(
            property("name"),
            json!({"description": "The thing's name.", "type": "string"})
        );
    }

    #[test]
    fn joins_a_doc_comments_wrapped_lines_within_a_paragraph() {
        assert_eq!(
            property("note")["description"],
            "A note kept with the thing, wrapped across lines.\n\nIts second paragraph."
        );
    }

    #[test]
    fn types_an_optional_property_without_null() {
        assert_eq!(property("note")["type"], "string");
    }

    #[test]
    fn refers_an_optional_property_to_its_definition_without_null() {
        assert_eq!(property("shade"), json!({"$ref": "#/$defs/Shade"}));
    }

    #[test]
    fn leaves_the_instance_types_doc_comment_out_of_the_schema() {
        assert_eq!(
            things()["schema"]["embedded"]
                .as_object()
                .map(|schema| schema.contains_key("description")),
            Some(false)
        );
    }

    const EXIST: &str = "https://raw.githubusercontent.com/PowerShell/DSC/main/schemas/v3/resource/properties/exist.json";
    const IN_DESIRED_STATE: &str = "https://raw.githubusercontent.com/PowerShell/DSC/main/schemas/v3/resource/properties/inDesiredState.json";

    fn bundled(id: &str) -> Value {
        things()["schema"]["embedded"]["$defs"][id].clone()
    }

    #[test]
    fn refers_exist_to_dscs_schema_under_the_fields_description_and_default() {
        assert_eq!(
            property("_exist"),
            json!({
                "$ref": EXIST,
                "default": true,
                "description": "Whether the thing should exist.",
            })
        );
    }

    #[test]
    fn bundles_dscs_exist_schema() {
        assert_eq!(
            bundled(EXIST),
            json!({
                "$id": EXIST,
                "$schema": "https://json-schema.org/draft/2020-12/schema",
                "default": true,
                "description": "Indicates whether the DSC resource instance should exist.",
                "enum": [false, true],
                "title": "Instance should exist",
                "type": "boolean",
            })
        );
    }

    #[test]
    fn refers_in_desired_state_to_dscs_schema() {
        assert_eq!(
            property("_inDesiredState"),
            json!({"$ref": IN_DESIRED_STATE})
        );
    }

    #[test]
    fn bundles_dscs_in_desired_state_schema_as_dsc_publishes_it() {
        assert_eq!(
            bundled(IN_DESIRED_STATE),
            json!({
                "$id": IN_DESIRED_STATE,
                "$schema": "https://json-schema.org/draft/2020-12/schema",
                "description": "Indicates whether the instance is in the desired state. This property is only returned by the `test` method.",
                "readOnly": true,
                "title": "Instance is in the Desired State",
                "type": ["boolean", "null"],
            })
        );
    }
}
