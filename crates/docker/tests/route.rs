use dotfiles_docker::{Route, route};
use std::ffi::OsStr;

#[test]
fn routes_through_the_vm_when_no_daemon_is_chosen() {
    assert_eq!(route(None, None), Route::ThroughVm);
}

#[test]
fn routes_through_the_vm_when_docker_host_is_empty() {
    assert_eq!(route(Some(OsStr::new("")), None), Route::ThroughVm);
}

#[test]
fn runs_direct_when_docker_host_is_set() {
    assert_eq!(
        route(Some(OsStr::new("tcp://elsewhere:2375")), None),
        Route::Direct
    );
}

// DOCKER_HOST would override the context, which docker only warns about.
#[test]
fn runs_direct_when_docker_context_is_set() {
    assert_eq!(route(None, Some(OsStr::new("elsewhere"))), Route::Direct);
}
