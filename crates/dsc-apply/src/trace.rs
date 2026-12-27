//! Which of dsc's trace lines reach the user. At the info level dsc traces
//! its own steps beside what each resource reports, and only the latter, with
//! warnings and errors, are worth a line.

use serde::Deserialize;

/// One line of `dsc --trace-format json`, keeping only what's read.
#[derive(Deserialize)]
struct Traced {
    level: String,
    fields: Fields,
}

#[derive(Deserialize)]
struct Fields {
    message: String,
}

/// The text to show for `line` of dsc's JSON trace, or `None` to drop it. A
/// line that isn't the trace's JSON shows as it is, so nothing is lost to a
/// format dsc changed.
#[must_use]
pub fn relayed(line: &str) -> Option<String> {
    let Ok(traced) = serde_json::from_str::<Traced>(line) else {
        return Some(line.to_owned());
    };
    let message = traced.fields.message;
    let said = from_resource(&message);
    match traced.level.as_str() {
        "ERROR" => Some(format!("error: {}", said.unwrap_or(&message))),
        "WARN" => Some(format!("warning: {}", said.unwrap_or(&message))),
        "INFO" => said.map(str::to_owned),
        _ => None,
    }
}

/// What a resource wrote, where `message` relays it: dsc puts the
/// resource's process ID before each line it relays from one.
fn from_resource(message: &str) -> Option<&str> {
    let (pid, said) = message.strip_prefix("PID ")?.split_once(": ")?;
    (!pid.is_empty() && pid.bytes().all(|byte| byte.is_ascii_digit())).then_some(said)
}

#[cfg(test)]
mod tests {
    use super::relayed;

    fn traced(level: &str, message: &str) -> String {
        serde_json::json!({
            "timestamp": "2026-12-27T04:16:53.259925Z",
            "level": level,
            "fields": { "message": message },
        })
        .to_string()
    }

    #[test]
    fn relays_a_resources_progress_without_its_process_id() {
        assert_eq!(
            relayed(&traced(
                "INFO",
                "PID 15829: dsc-termux-package: installing proot"
            )),
            Some("dsc-termux-package: installing proot".to_owned())
        );
    }

    #[test]
    fn drops_dscs_own_steps() {
        assert_eq!(
            relayed(&traced("INFO", "Invoking get 'Spike/Log' using 'spike.sh'")),
            None
        );
    }

    #[test]
    fn relays_a_warning_under_its_level() {
        assert_eq!(
            relayed(&traced(
                "WARN",
                "PID 15829: dsc-symlink-list: deploy is taken"
            )),
            Some("warning: dsc-symlink-list: deploy is taken".to_owned())
        );
    }

    #[test]
    fn relays_dscs_own_errors() {
        assert_eq!(
            relayed(&traced(
                "ERROR",
                "Command: Resource 'pkg' [exit code 1] boom"
            )),
            Some("error: Command: Resource 'pkg' [exit code 1] boom".to_owned())
        );
    }

    #[test]
    fn drops_debug_lines_from_a_resource() {
        assert_eq!(relayed(&traced("DEBUG", "PID 15829: detail")), None);
    }

    #[test]
    fn drops_a_message_that_merely_mentions_a_pid() {
        assert_eq!(relayed(&traced("INFO", "PID file: /var/run/dsc.pid")), None);
    }

    #[test]
    fn relays_a_line_that_is_not_json_as_it_is() {
        assert_eq!(
            relayed("thread 'main' panicked"),
            Some("thread 'main' panicked".to_owned())
        );
    }
}
