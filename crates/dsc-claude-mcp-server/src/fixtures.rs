//! Values the crate's tests build their cases from.

use crate::Server;
use serde_json::Value;

/// `value` as a server definition.
///
/// # Panics
///
/// When `value` isn't an object.
pub(crate) fn server(value: Value) -> Server {
    match value {
        Value::Object(map) => map,
        other => panic!("not an object: {other}"),
    }
}
