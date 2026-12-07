#![cfg(unix)]

use dotfiles_termux::exit_code;
use std::process::{Command, ExitStatus};

fn sh(script: &str) -> ExitStatus {
    Command::new("sh").args(["-c", script]).status().unwrap()
}

#[test]
fn reports_the_code_a_child_exited_with() {
    assert_eq!(exit_code(sh("exit 3")), 3);
}

#[test]
fn reports_zero_for_a_child_that_succeeded() {
    assert_eq!(exit_code(sh("exit 0")), 0);
}

// A shell reports 128 plus the signal for a child a signal ended.
#[test]
fn reports_128_plus_the_signal_that_ended_a_child() {
    assert_eq!(exit_code(sh("kill -TERM $$")), 128 + 15);
}
