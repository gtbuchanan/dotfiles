//! Values the crate's tests build their cases from.

use crate::instance::Instance;
use serde_json::Value;

/// `value` as an instance.
///
/// # Panics
///
/// When `value` isn't one.
pub(crate) fn instance(value: Value) -> Instance {
    serde_json::from_value(value).expect("an instance")
}

/// `instance` as it's reported back.
///
/// # Panics
///
/// When it can't be serialized.
pub(crate) fn reported(instance: &Instance) -> Value {
    serde_json::to_value(instance).expect("JSON")
}
