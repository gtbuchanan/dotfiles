//! Values the crate's tests build their cases from.

use crate::symlink::instance::Instance;
use serde_json::{Value, json};

/// The target the tests' instances ask for.
pub(crate) const TARGET: &str = "/home/user/.ssh/start_agent.sh";

/// A link at `/home/user/agent.sh` to `TARGET`, kept or removed by `exist`.
///
/// # Panics
///
/// Never: the instance is well formed.
pub(crate) fn instance(exist: bool) -> Instance {
    serde_json::from_value(
        json!({"path": "/home/user/agent.sh", "target": TARGET, "_exist": exist}),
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
