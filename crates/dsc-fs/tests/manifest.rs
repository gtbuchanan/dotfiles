//! Runs the built `dsc-fs manifest`, whose output dsc discovers every bundled type by.

use gtbuchanan_test_utils::Sandbox;
use std::process::Command;

#[test]
fn prints_every_bundled_types_manifest() {
    let sandbox = Sandbox::new();
    let output = sandbox.output(Command::new(env!("CARGO_BIN_EXE_dsc-fs")).arg("manifest"));
    let manifests: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("the manifests as JSON");
    // The crate's version is redacted so a release doesn't rewrite the snapshot.
    insta::assert_json_snapshot!(manifests, {".resources[].version" => "[version]"});
}
