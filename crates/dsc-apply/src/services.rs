//! The OS's service manager, behind `Services`.

/// The service manager of the OS `dsc-apply` was built for.
pub struct Native;

#[cfg(windows)]
mod windows {
    use super::Native;
    use dotfiles_dsc_apply::Services;
    use std::ffi::OsStr;
    use std::time::{Duration, Instant};
    use windows_service::Error;
    use windows_service::service::{Service, ServiceAccess, ServiceState};
    use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};

    /// `ERROR_SERVICE_DOES_NOT_EXIST`.
    const NOT_INSTALLED: i32 = 1060;
    /// How long a service gets to stop before the restart gives up.
    const STOP_TIMEOUT: Duration = Duration::from_secs(30);

    /// `service`, or `None` when it isn't installed.
    fn open(service: &str, access: ServiceAccess) -> Result<Option<Service>, String> {
        let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT)
            .map_err(|error| format!("couldn't open the service manager: {error}"))?;
        match manager.open_service(service, access) {
            Ok(handle) => Ok(Some(handle)),
            Err(Error::Winapi(error)) if error.raw_os_error() == Some(NOT_INSTALLED) => Ok(None),
            Err(error) => Err(format!("couldn't open {service}: {error}")),
        }
    }

    fn state(handle: &Service, service: &str) -> Result<ServiceState, String> {
        handle
            .query_status()
            .map(|status| status.current_state)
            .map_err(|error| format!("couldn't query {service}: {error}"))
    }

    impl Services for Native {
        /* A service that isn't installed isn't running, so a host without
        it has nothing to restart. */
        fn running(&self, service: &str) -> Result<bool, String> {
            match open(service, ServiceAccess::QUERY_STATUS)? {
                Some(handle) => Ok(state(&handle, service)? == ServiceState::Running),
                None => Ok(false),
            }
        }

        fn restart(&self, service: &str) -> Result<(), String> {
            let access = ServiceAccess::QUERY_STATUS | ServiceAccess::STOP | ServiceAccess::START;
            let handle =
                open(service, access)?.ok_or_else(|| format!("{service} isn't installed"))?;
            handle
                .stop()
                .map_err(|error| format!("couldn't stop {service}: {error}"))?;
            /* stop only asks; start fails until the service has stopped. */
            let deadline = Instant::now() + STOP_TIMEOUT;
            while state(&handle, service)? != ServiceState::Stopped {
                if Instant::now() > deadline {
                    return Err(format!("{service} didn't stop within {STOP_TIMEOUT:?}"));
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            handle
                .start::<&OsStr>(&[])
                .map_err(|error| format!("couldn't start {service}: {error}"))
        }
    }
}

/* The DSC runner is Windows-only so far. Another OS's runner brings its
service manager with it. */
#[cfg(not(windows))]
impl dotfiles_dsc_apply::Services for Native {
    fn running(&self, service: &str) -> Result<bool, String> {
        Err(format!(
            "can't query {service}: dsc-apply manages no services on this OS yet"
        ))
    }

    fn restart(&self, service: &str) -> Result<(), String> {
        Err(format!(
            "can't restart {service}: dsc-apply manages no services on this OS yet"
        ))
    }
}
