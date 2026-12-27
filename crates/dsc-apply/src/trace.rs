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

/// The text to show for `line` of dsc's JSON trace, or `None` to drop it,
/// given the programs `hidden` from dsc. A line that isn't the trace's JSON
/// shows as it is, so nothing is lost to a format dsc changed.
#[must_use]
pub fn relayed(line: &str, hidden: &[String]) -> Option<String> {
    let Ok(traced) = serde_json::from_str::<Traced>(line) else {
        return Some(line.to_owned());
    };
    let message = traced.fields.message;
    let said = from_resource(&message);
    match traced.level.as_str() {
        "ERROR" => Some(format!("error: {}", said.unwrap_or(&message))),
        "WARN" if said.is_none() && skipped_for_hiding(&message, hidden) => None,
        "WARN" => Some(format!("warning: {}", said.unwrap_or(&message))),
        "INFO" => said.map(str::to_owned),
        _ => None,
    }
}

/// Whether `message` is dsc skipping a discovery extension for want of a
/// program among `hidden`, which dsc-apply already reported hiding.
fn skipped_for_hiding(message: &str, hidden: &[String]) -> bool {
    message.contains("failed to discover resources")
        && hidden
            .iter()
            .any(|program| message.contains(&format!("for executable '{program}'")))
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

    const APPX: &str = "Extension 'Microsoft.Windows.Appx/Discover' failed to discover resources: Command: Operation Executable 'powershell' not found with working directory 'C:\\dsc' for executable 'powershell.exe'";

    fn relayed_alone(line: &str) -> Option<String> {
        relayed(line, &[])
    }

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
            relayed_alone(&traced(
                "INFO",
                "PID 15829: dsc-termux-package: installing proot"
            )),
            Some("dsc-termux-package: installing proot".to_owned())
        );
    }

    #[test]
    fn drops_dscs_own_steps() {
        assert_eq!(
            relayed_alone(&traced("INFO", "Invoking get 'Spike/Log' using 'spike.sh'")),
            None
        );
    }

    #[test]
    fn relays_a_warning_under_its_level() {
        assert_eq!(
            relayed_alone(&traced(
                "WARN",
                "PID 15829: dsc-symlink-list: deploy is taken"
            )),
            Some("warning: dsc-symlink-list: deploy is taken".to_owned())
        );
    }

    #[test]
    fn relays_dscs_own_errors() {
        assert_eq!(
            relayed_alone(&traced(
                "ERROR",
                "Command: Resource 'pkg' [exit code 1] boom"
            )),
            Some("error: Command: Resource 'pkg' [exit code 1] boom".to_owned())
        );
    }

    #[test]
    fn drops_debug_lines_from_a_resource() {
        assert_eq!(relayed_alone(&traced("DEBUG", "PID 15829: detail")), None);
    }

    #[test]
    fn drops_a_message_that_merely_mentions_a_pid() {
        assert_eq!(
            relayed_alone(&traced("INFO", "PID file: /var/run/dsc.pid")),
            None
        );
    }

    #[test]
    fn relays_a_line_that_is_not_json_as_it_is() {
        assert_eq!(
            relayed_alone("thread 'main' panicked"),
            Some("thread 'main' panicked".to_owned())
        );
    }

    #[test]
    fn drops_the_discovery_warning_for_a_program_it_hid() {
        assert_eq!(
            relayed(&traced("WARN", APPX), &["powershell.exe".to_owned()]),
            None
        );
    }

    #[test]
    fn relays_the_discovery_warning_for_a_program_it_did_not_hide() {
        assert!(relayed(&traced("WARN", APPX), &["pwsh".to_owned()]).is_some());
    }

    #[test]
    fn relays_another_warning_from_dsc_naming_a_program_it_hid() {
        assert!(
            relayed(
                &traced(
                    "WARN",
                    "Resource 'x' timed out for executable 'powershell.exe'"
                ),
                &["powershell.exe".to_owned()]
            )
            .is_some()
        );
    }

    #[test]
    fn relays_a_resources_warning_that_reads_like_a_skipped_extension() {
        assert!(
            relayed(
                &traced("WARN", &format!("PID 7: dsc-thing: {APPX}")),
                &["powershell.exe".to_owned()]
            )
            .is_some()
        );
    }
}
