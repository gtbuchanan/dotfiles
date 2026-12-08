//! Runs Termux's docker CLI against the Docker daemon in the Debian VM of
//! Android's Terminal app. Termux can run no daemon of its own without root,
//! and `avf provision` installs one in the VM, which docker reaches over ssh
//! through the `avf` host's shared connection.

use std::ffi::OsStr;

/// The daemon docker reaches through the `avf` host.
pub const VM_HOST: &str = "ssh://avf";

/// Where docker's daemon comes from.
#[derive(Debug, PartialEq, Eq)]
pub enum Route {
    /// The caller picked a daemon, so docker runs untouched.
    Direct,
    /// Mount `~/code` in the VM, then point docker at its daemon.
    ThroughVm,
}

/// Picks the route from `DOCKER_HOST` and `DOCKER_CONTEXT`. Either one set
/// picks another daemon; `DOCKER_HOST` would also override a context, which
/// docker only warns about. Empty counts as unset, as it does for docker.
#[must_use]
pub fn route(docker_host: Option<&OsStr>, docker_context: Option<&OsStr>) -> Route {
    let chosen = |value: Option<&OsStr>| value.is_some_and(|value| !value.is_empty());
    if chosen(docker_host) || chosen(docker_context) {
        Route::Direct
    } else {
        Route::ThroughVm
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
