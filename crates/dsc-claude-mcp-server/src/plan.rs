//! The `Dotfiles/ClaudeMcpServer` resource's decisions that `lib` doesn't
//! already hold.

use crate::{Desired, Server, settled};

/// Whether `set` left `name` as `desired` asks, from what Claude holds after.
///
/// # Errors
///
/// When it didn't.
pub(crate) fn verify(name: &str, desired: &Desired, after: Option<&Server>) -> Result<(), String> {
    if settled(desired, after) {
        Ok(())
    } else {
        Err(format!(
            "Claude doesn't hold {name} as declared after registering it"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::verify;
    use crate::Desired;
    use crate::fixtures::server;
    use serde_json::json;

    #[test]
    fn passes_a_server_held_as_declared() {
        let held = server(json!({"type": "http", "url": "https://x"}));
        assert_eq!(
            verify("docs", &Desired::Present(held.clone()), Some(&held)),
            Ok(())
        );
    }

    #[test]
    fn fails_a_server_still_missing() {
        let wanted = server(json!({"type": "http", "url": "https://x"}));
        assert_eq!(
            verify("docs", &Desired::Present(wanted), None),
            Err("Claude doesn't hold docs as declared after registering it".to_owned())
        );
    }

    #[test]
    fn fails_a_server_still_registered_when_absent() {
        let held = server(json!({"type": "http", "url": "https://x"}));
        assert!(verify("docs", &Desired::Absent, Some(&held)).is_err());
    }
}
