//! The `Dotfiles/ClaudeMcpServer` resource's decisions that `lib` doesn't
//! already hold.

use crate::error::Error;
use crate::{Desired, Server, settled};

/// Whether `set` left `name` as `desired` asks, from what Claude holds after.
///
/// # Errors
///
/// When it didn't.
pub(crate) fn verify(name: &str, desired: &Desired, after: Option<&Server>) -> Result<(), Error> {
    if settled(desired, after) {
        Ok(())
    } else {
        Err(Error::NotHeldAsDeclared {
            name: name.to_owned(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::verify;
    use crate::Desired;
    use crate::error::Error;
    use crate::fixtures::server;
    use serde_json::json;

    #[test]
    fn passes_a_server_held_as_declared() {
        let held = server(json!({"type": "http", "url": "https://x"}));
        assert_eq!(
            verify("docs", &Desired::Present(held.clone()), Some(&held)).ok(),
            Some(())
        );
    }

    #[test]
    fn fails_a_server_still_missing() {
        let wanted = server(json!({"type": "http", "url": "https://x"}));
        assert!(matches!(
            verify("docs", &Desired::Present(wanted), None),
            Err(Error::NotHeldAsDeclared { name }) if name == "docs"
        ));
    }

    #[test]
    fn fails_a_server_still_registered_when_absent() {
        let held = server(json!({"type": "http", "url": "https://x"}));
        assert!(matches!(
            verify("docs", &Desired::Absent, Some(&held)),
            Err(Error::NotHeldAsDeclared { .. })
        ));
    }
}
