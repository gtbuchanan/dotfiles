//! Runs the built avf against a sandbox standing in for Termux and the VM.
#![cfg(unix)]

mod bootstrap;
mod mount;
mod provision;
mod support;
mod up;

use support::{fixture, run};

#[test]
fn rejects_an_unknown_subcommand() {
    let sandbox = fixture();

    let output = run(&sandbox, &["frobnicate"]);

    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn rejects_a_subcommand_that_is_not_unicode() {
    use std::os::unix::ffi::OsStrExt;
    let sandbox = fixture();

    let output = run(&sandbox, &[std::ffi::OsStr::from_bytes(b"\xff")]);

    assert_eq!(output.status.code(), Some(2));
}
