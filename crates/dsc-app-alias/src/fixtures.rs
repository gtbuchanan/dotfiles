//! Values the crate's tests build their cases from.

use crate::instance::Instance;
use serde_json::{Value, json};

/// The `wt.exe` alias, kept or removed by `exist`.
///
/// # Panics
///
/// Never: the instance is well formed.
pub(crate) fn instance(exist: bool) -> Instance {
    serde_json::from_value(json!({"name": "wt.exe", "_exist": exist})).expect("an instance")
}

/// `instance` as it's reported back.
///
/// # Panics
///
/// When it can't be serialized.
pub(crate) fn reported(instance: &Instance) -> Value {
    serde_json::to_value(instance).expect("JSON")
}
