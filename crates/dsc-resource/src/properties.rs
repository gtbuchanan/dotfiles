//! The properties DSC defines for every resource that takes them, typed so
//! an instance declares one by its field's type alone, and the schema of
//! `_inDesiredState`, which no instance declares. Each names DSC's own
//! schema by the `$ref` DSC's manifest schema expects and bundles it under
//! `$defs`, since dsc can't resolve its canonical schemas yet
//! (PowerShell/DSC#1033).

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::borrow::Cow;

/// `_exist`: whether the instance should exist, which DSC treats as true
/// when an instance leaves it out. The field's doc comment says what false
/// does to the resource.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(transparent)]
pub struct Exist(pub bool);

impl Exist {
    /// Whether the instance should exist: a serde `skip_serializing_if` for
    /// a resource that reports `_exist` only when it's false:
    /// `#[serde(skip_serializing_if = "Exist::is_true")]`. It takes a
    /// reference because serde passes one.
    #[must_use]
    pub const fn is_true(&self) -> bool {
        self.0
    }
}

impl Default for Exist {
    fn default() -> Self {
        Self(true)
    }
}

impl JsonSchema for Exist {
    fn schema_name() -> Cow<'static, str> {
        "Exist".into()
    }

    fn inline_schema() -> bool {
        true
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        bundle(
            generator,
            json_schema!({
                "$id": "https://raw.githubusercontent.com/PowerShell/DSC/main/schemas/v3/resource/properties/exist.json",
                "$schema": "https://json-schema.org/draft/2020-12/schema",
                "default": true,
                "description": "Indicates whether the DSC resource instance should exist.",
                "enum": [false, true],
                "title": "Instance should exist",
                "type": "boolean",
            }),
        )
    }
}

/// The schema of `_inDesiredState`, which `run` adds to what `test`
/// reports and the manifest adds to every instance's schema, so no instance
/// declares it.
pub(crate) struct InDesiredState;

impl JsonSchema for InDesiredState {
    fn schema_name() -> Cow<'static, str> {
        "InDesiredState".into()
    }

    fn inline_schema() -> bool {
        true
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        bundle(
            generator,
            json_schema!({
                "$id": "https://raw.githubusercontent.com/PowerShell/DSC/main/schemas/v3/resource/properties/inDesiredState.json",
                "$schema": "https://json-schema.org/draft/2020-12/schema",
                "description": "Indicates whether the instance is in the desired state. This property is only returned by the `test` method.",
                "readOnly": true,
                "title": "Instance is in the Desired State",
                "type": ["boolean", "null"],
            }),
        )
    }
}

/// Bundles DSC's `canonical` schema under `$defs`, keyed by its `$id`, and
/// refers to it there.
fn bundle(generator: &mut SchemaGenerator, canonical: Schema) -> Schema {
    let id = canonical
        .get("$id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    generator
        .definitions_mut()
        .insert(id.clone(), canonical.to_value());
    json_schema!({"$ref": id})
}

#[cfg(test)]
mod tests {
    use super::Exist;
    use serde::{Deserialize, Serialize};

    #[derive(Deserialize)]
    struct Thing {
        #[serde(rename = "_exist", default)]
        exist: Exist,
    }

    #[derive(Serialize)]
    struct Reported {
        #[serde(rename = "_exist", skip_serializing_if = "Exist::is_true")]
        exist: Exist,
    }

    #[test]
    fn leaves_out_an_exist_that_is_true() {
        let reported = serde_json::to_value(Reported { exist: Exist(true) }).expect("JSON");
        assert_eq!(reported, serde_json::json!({}));
    }

    #[test]
    fn reports_an_exist_that_is_false() {
        let reported = serde_json::to_value(Reported {
            exist: Exist(false),
        })
        .expect("JSON");
        assert_eq!(reported, serde_json::json!({"_exist": false}));
    }

    #[test]
    fn defaults_exist_to_true() {
        let thing: Thing = serde_json::from_str("{}").expect("a thing");
        assert_eq!(thing.exist, Exist(true));
    }
}
