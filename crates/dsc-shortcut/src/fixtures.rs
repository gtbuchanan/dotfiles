//! Values the crate's tests build their cases from.

use crate::instance::Instance;
use serde_json::{Value, json};

/// The target the tests' instances ask for.
pub(crate) const TARGET: &str = r"C:\Programs\WezTerm\wezterm-gui.exe";

/// A shortcut to `TARGET`, kept or removed by `exist`.
///
/// # Panics
///
/// Never: the instance is well formed.
pub(crate) fn instance(exist: bool) -> Instance {
    serde_json::from_value(
        json!({"path": r"C:\Links\WezTerm.lnk", "target": TARGET, "_exist": exist}),
    )
    .expect("an instance")
}

/// `instance` as it's reported back.
///
/// # Panics
///
/// When it can't be serialized.
pub(crate) fn reported(instance: &Instance) -> Value {
    serde_json::to_value(instance).expect("JSON")
}
