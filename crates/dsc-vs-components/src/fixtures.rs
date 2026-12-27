//! Values the crate's tests build their cases from.

use crate::instance::Instance;
use serde_json::{Value, json};

/// The product every fixture installation is.
pub(crate) const PRODUCT: &str = "Microsoft.VisualStudio.Product.Community";

/// The channel every fixture installation is from.
pub(crate) const CHANNEL: &str = "VisualStudio.18.Release";

/// Where every fixture installation is.
pub(crate) const PATH: &str = "C:\\VS\\Community";

/// A component the fixtures install or leave out.
pub(crate) const VC: &str = "Microsoft.VisualStudio.Component.VC.Tools.x86.x64";

/// `value` as an instance.
///
/// # Panics
///
/// When `value` isn't one.
pub(crate) fn instance(value: Value) -> Instance {
    serde_json::from_value(value).expect("an instance")
}

/// An instance of the fixture installation that keeps `components`
/// installed, or uninstalled where `exist` is false.
pub(crate) fn wanting(components: &[&str], exist: bool) -> Instance {
    instance(json!({
        "productId": PRODUCT,
        "channelId": CHANNEL,
        "components": components,
        "_exist": exist,
    }))
}

/// `instance` as it's reported back.
///
/// # Panics
///
/// When it can't be serialized.
pub(crate) fn reported(instance: &Instance) -> Value {
    serde_json::to_value(instance).expect("JSON")
}

/// What vswhere prints for the fixture installation holding `packages`.
pub(crate) fn listing(packages: &[&str]) -> String {
    let packages: Vec<Value> = packages.iter().map(|id| json!({ "id": id })).collect();
    json!([{
        "installationPath": PATH,
        "productId": PRODUCT,
        "channelId": CHANNEL,
        "packages": packages,
    }])
    .to_string()
}

/// What vswhere prints with nothing installed.
pub(crate) fn nothing() -> String {
    "[]".to_owned()
}
