//! Claude Code's `PreToolUse` hook contract.

use crate::denial::Denial;
use serde_json::{Value, json};

/// Every `command` string in the payload, at any depth: any one of them
/// denying is enough, so another field carrying the same key cannot walk the
/// guard off the real command.
///
/// # Errors
///
/// When the payload is not JSON.
pub fn commands(payload: &str) -> Result<Vec<String>, serde_json::Error> {
    Ok(command_strings(&serde_json::from_str(payload)?))
}

fn command_strings(value: &Value) -> Vec<String> {
    match value {
        Value::Object(fields) => fields
            .iter()
            .flat_map(|(key, field)| match (key.as_str(), field) {
                ("command", Value::String(command)) => vec![command.clone()],
                _ => command_strings(field),
            })
            .collect(),
        Value::Array(items) => items.iter().flat_map(command_strings).collect(),
        _ => Vec::new(),
    }
}

/// The `PreToolUse` output that refuses the tool call.
#[must_use]
pub fn deny(denial: Denial) -> String {
    json!({
        "hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "permissionDecision": "deny",
            "permissionDecisionReason": denial.reason(),
        }
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::{commands, deny};
    use crate::denial::Denial;
    use serde_json::Value;

    const NONE: [String; 0] = [];

    fn read(payload: &str) -> Vec<String> {
        commands(payload).unwrap()
    }

    #[test]
    fn the_tool_input_command_is_read() {
        let payload =
            r#"{"tool_name":"Bash","tool_input":{"command":"hass-vault check","description":"x"}}"#;
        assert_eq!(read(payload), ["hass-vault check"]);
    }

    #[test]
    fn escapes_in_a_command_are_decoded() {
        let payload = r#"{"tool_input":{"command":"echo \"a\"\nhass-vault"}}"#;
        assert_eq!(read(payload), ["echo \"a\"\nhass-vault"]);
    }

    #[test]
    fn every_command_at_any_depth_is_read() {
        /* Any one of them denying is enough, so another field carrying the
         * same key cannot walk the guard off the real command. */
        let payload = r#"{"command":"a","tool_input":{"command":"b","nested":[{"command":"c"}]}}"#;
        let mut found = read(payload);
        found.sort();
        assert_eq!(found, ["a", "b", "c"]);
    }

    #[test]
    fn the_description_is_not_read() {
        // Model-authored prose that is never executed.
        let payload = r#"{"tool_input":{"command":"ls","description":"hass-vault credential"}}"#;
        assert_eq!(read(payload), ["ls"]);
    }

    #[test]
    fn a_payload_without_a_command_has_none() {
        assert_eq!(
            read(r#"{"tool_name":"Read","tool_input":{"file_path":"/x"}}"#),
            NONE
        );
    }

    #[test]
    fn a_command_that_is_not_a_string_is_skipped() {
        assert_eq!(
            read(r#"{"tool_input":{"command":{"command_text":1}}}"#),
            NONE
        );
    }

    #[test]
    fn input_that_is_not_json_is_unreadable() {
        assert!(commands("not json at all").is_err());
        assert!(commands("").is_err());
    }

    #[test]
    fn a_lone_surrogate_escape_is_unreadable() {
        /* JavaScript's JSON.stringify writes one without complaint and
         * serde_json refuses it, so an agent can send one. */
        assert!(commands(r#"{"tool_input":{"command":"ls \ud800"}}"#).is_err());
    }

    #[test]
    fn a_deny_is_the_pretooluse_decision_with_its_reason() {
        let output: Value = serde_json::from_str(&deny(Denial::HassVault)).unwrap();
        let decision = &output["hookSpecificOutput"];
        assert_eq!(decision["hookEventName"], "PreToolUse");
        assert_eq!(decision["permissionDecision"], "deny");
        assert_eq!(
            decision["permissionDecisionReason"],
            Denial::HassVault.reason()
        );
    }
}
