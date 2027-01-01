//! What a resource crate's tests share, behind the `testing` feature: the
//! manifest its binary prints, which
//! [`assert_manifest!`](crate::assert_manifest!) snapshots.

use gtbuchanan_test_utils::Sandbox;
#[doc(hidden)]
pub use insta;
use std::process::Command;

/// The manifest `binary` prints for `manifest`, as JSON.
///
/// # Panics
///
/// When the binary can't run, exits unsuccessfully, or prints anything but
/// JSON.
#[must_use]
pub fn manifest(binary: &str) -> serde_json::Value {
    /* Spawned under the sandbox's lock, which every test spawning through
     * gtbuchanan-test-utils shares: a fork outside it can hold another
     * test's stub open for writing as that test execs it, which fails. */
    let output = Sandbox::new().output(Command::new(binary).arg("manifest"));
    printed(
        binary,
        output.status.success(),
        &output.stdout,
        &output.stderr,
    )
}

/// Snapshots the manifest `binary` prints, with its version redacted so a
/// release doesn't rewrite the snapshot. A macro, not a function, so insta
/// names the snapshot after the test that calls it.
///
/// # Example
///
/// The example is not compiled: Cargo sets `CARGO_BIN_EXE_<name>` only for an
/// integration test.
///
/// ```ignore
/// #[test]
/// fn prints_its_manifest() {
///     dotfiles_dsc_resource::assert_manifest!(env!("CARGO_BIN_EXE_dsc-download"));
/// }
/// ```
#[macro_export]
macro_rules! assert_manifest {
    ($binary:expr $(,)?) => {{
        let manifest = $crate::testing::manifest($binary);
        $crate::testing::insta::assert_json_snapshot!(manifest, {
            ".version" => "[version]",
            ".resources[].version" => "[version]",
        });
    }};
}

/// The manifest `binary` printed to `stdout`, as JSON, if it `succeeded`.
fn printed(binary: &str, succeeded: bool, stdout: &[u8], stderr: &[u8]) -> serde_json::Value {
    assert!(
        succeeded,
        "{binary} manifest failed: {}",
        String::from_utf8_lossy(stderr).trim_end()
    );
    serde_json::from_slice(stdout)
        .unwrap_or_else(|error| panic!("{binary} printed no manifest: {error}"))
}

#[cfg(test)]
mod tests {
    use super::printed;
    use serde_json::json;

    #[test]
    fn parses_what_a_binary_prints() {
        assert_eq!(
            printed("dsc-pens", true, br#"{"type":"Test/Pen"}"#, b""),
            json!({ "type": "Test/Pen" })
        );
    }

    #[test]
    #[should_panic(expected = "dsc-pens manifest failed: refused")]
    fn refuses_a_binary_that_exits_unsuccessfully() {
        let _ = printed("dsc-pens", false, b"{}", b"refused\n");
    }
}
