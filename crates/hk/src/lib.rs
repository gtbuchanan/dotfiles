//! What Termux's `hk` launcher reads from hk's arguments and output.

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::{Child, ExitStatus};
use std::time::Duration;

/// The directory `--cd` names, if it names one: the last before any `--`,
/// past which arguments belong to the step hk runs.
#[must_use]
pub fn cd(args: &[OsString]) -> Option<PathBuf> {
    let options = args.iter().take_while(|arg| *arg != "--");
    let mut following = args.iter().skip(1).map(Some).chain([None]);
    options
        .filter_map(|arg| {
            let next = following.next().flatten();
            let arg = arg.to_str()?;
            match arg.strip_prefix("--cd=") {
                Some(dir) => Some(PathBuf::from(dir)),
                None => (arg == "--cd").then_some(next).flatten().map(PathBuf::from),
            }
        })
        .last()
}

/// The package URL `hk validate`'s output says pklr failed to fetch, if it
/// says so.
#[must_use]
pub fn missing_package(validate_output: &str) -> Option<&str> {
    let (_, rest) = validate_output.split_once("HTTP fetch failed for ")?;
    Some(rest.split_whitespace().next()?.trim_end_matches(':'))
}

/// The URLs each redirect in `curl -I`'s headers sends the request on to.
#[must_use]
pub fn locations(headers: &str) -> Vec<&str> {
    headers
        .lines()
        .filter_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case("location").then(|| value.trim())
        })
        .collect()
}

/// Waits up to `limit` for `child`, then kills it.
///
/// # Errors
///
/// When the child's status can't be read.
pub fn wait_with_deadline(
    child: &mut Child,
    limit: Duration,
) -> std::io::Result<Option<ExitStatus>> {
    let deadline = std::time::Instant::now() + limit;
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status));
        }
        if std::time::Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(None);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[cfg(test)]
mod tests {
    use super::{cd, locations, missing_package};
    use std::ffi::OsString;
    use std::path::Path;

    fn args(values: &[&str]) -> Vec<OsString> {
        values.iter().map(OsString::from).collect()
    }

    #[test]
    fn names_no_directory_without_cd() {
        assert_eq!(cd(&args(&["check"])), None);
    }

    #[test]
    fn names_the_directory_cd_names() {
        assert_eq!(
            cd(&args(&["--cd", "/there", "check"])).as_deref(),
            Some(Path::new("/there"))
        );
    }

    #[test]
    fn reads_cd_with_an_equals_sign() {
        assert_eq!(
            cd(&args(&["--cd=/there", "check"])).as_deref(),
            Some(Path::new("/there"))
        );
    }

    #[test]
    fn names_no_directory_for_a_trailing_cd() {
        assert_eq!(cd(&args(&["--cd"])), None);
    }

    #[test]
    fn takes_the_last_cd() {
        assert_eq!(
            cd(&args(&["--cd", "/a", "check", "--cd=/b"])).as_deref(),
            Some(Path::new("/b"))
        );
    }

    #[test]
    fn reads_no_cd_after_the_end_of_hks_options() {
        assert_eq!(
            cd(&args(&["--cd", "/a", "run", "step", "--", "--cd", "/b"])).as_deref(),
            Some(Path::new("/a"))
        );
    }

    #[test]
    fn names_the_package_pklr_failed_to_fetch() {
        let output = "Error: Failed to load configuration\n\nCaused by:\n   \
                      0: HTTP fetch failed for https://github.com/o/r/releases/download/p@1/p@1.zip:\n   \
                      1: error sending request\n";
        assert_eq!(
            missing_package(output),
            Some("https://github.com/o/r/releases/download/p@1/p@1.zip")
        );
    }

    #[test]
    fn names_no_package_for_another_failure() {
        assert_eq!(missing_package("Error: hk.pkl:3: unexpected token\n"), None);
    }

    #[test]
    fn reads_each_redirect_in_any_case() {
        let headers = "HTTP/2 302\r\nLocation: https://a.example/x\r\n\r\n\
                       HTTP/2 302\r\nlocation: https://b.example/y\r\n\r\n\
                       HTTP/2 200\r\ncontent-length: 1\r\n\r\n";
        assert_eq!(
            locations(headers),
            ["https://a.example/x", "https://b.example/y"]
        );
    }

    #[cfg(unix)]
    mod deadline {
        use crate::wait_with_deadline;
        use std::time::Duration;

        #[test]
        fn kills_a_child_that_outlives_the_deadline() {
            let mut child = std::process::Command::new("sleep")
                .arg("30")
                .spawn()
                .unwrap();
            let started = std::time::Instant::now();

            let status = wait_with_deadline(&mut child, Duration::from_millis(100)).unwrap();

            /* Well short of the sleep, so only a kill can have ended it. */
            assert_eq!(
                (status, started.elapsed() < Duration::from_secs(10)),
                (None, true)
            );
        }

        #[test]
        fn returns_the_status_of_a_child_that_finishes_in_time() {
            let mut child = std::process::Command::new("true").spawn().unwrap();

            let status = wait_with_deadline(&mut child, Duration::from_secs(30)).unwrap();

            assert!(status.is_some_and(|status| status.success()));
        }
    }
}
