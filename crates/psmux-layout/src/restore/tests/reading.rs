//! Reading what psmux prints: the default shell's name, a look at an
//! existing session, and a pane's readiness.

use crate::restore::{Poll, look, ready_target, shell_name};

#[test]
fn names_the_shell_a_windows_path_runs() {
    assert_eq!(
        shell_name("C:\\Program Files\\PowerShell\\7\\pwsh.exe\n").as_deref(),
        Some("pwsh")
    );
}

#[test]
fn names_the_shell_an_upper_case_exe_runs() {
    assert_eq!(shell_name("C:\\Windows\\CMD.EXE").as_deref(), Some("CMD"));
}

#[test]
fn names_the_shell_a_unix_path_runs() {
    assert_eq!(shell_name("/usr/bin/bash").as_deref(), Some("bash"));
}

#[test]
fn names_no_shell_from_nothing() {
    assert_eq!(shell_name("\n"), None);
}

#[test]
fn finds_the_placeholder_pane_idle_at_the_shell() {
    assert_eq!(
        look(Some("pwsh 7.33\n"), "pwsh"),
        Poll::Done(Some("7.33".to_owned()))
    );
}

#[test]
fn finds_no_placeholder_in_a_session_of_two_panes() {
    assert_eq!(look(Some("pwsh 7.0\npwsh 7.1\n"), "pwsh"), Poll::Done(None));
}

#[test]
fn finds_no_placeholder_in_a_session_that_has_gone() {
    assert_eq!(look(None, "pwsh"), Poll::Done(None));
}

#[test]
fn waits_on_a_lone_pane_running_something_else() {
    assert_eq!(look(Some("mise 7.33\n"), "pwsh"), Poll::Pending);
}

#[test]
fn reads_a_pane_idle_at_its_prompt_as_ready() {
    assert_eq!(
        ready_target("main:30.34 pwsh 45", "pwsh"),
        Some("main:30.34")
    );
}

#[test]
fn reads_a_pane_before_its_prompt_as_not_ready() {
    assert_eq!(ready_target("main:30.34 pwsh 0", "pwsh"), None);
}

#[test]
fn reads_a_pane_running_something_else_as_not_ready() {
    assert_eq!(ready_target("main:30.34 claude 45", "pwsh"), None);
}

#[test]
fn reads_a_session_name_with_a_space_whole() {
    assert_eq!(
        ready_target("my work:1.0 pwsh 3", "pwsh"),
        Some("my work:1.0")
    );
}
