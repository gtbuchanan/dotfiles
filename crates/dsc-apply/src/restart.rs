//! Restarting the services a document reconfigured, which read their
//! configuration only at start.

use crate::apply::Error;
use crate::changes::Change;
use std::io::Write;

/// A service that reads its configuration only at start, and the resources
/// that configure it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Restart {
    pub service: String,
    pub resources: Vec<String>,
}

impl std::str::FromStr for Restart {
    type Err = String;

    /// Parses `service=resource,resource`.
    fn from_str(spec: &str) -> Result<Self, Self::Err> {
        let invalid = || format!("expected service=resource,resource, not {spec:?}");
        let (service, resources) = spec.split_once('=').ok_or_else(invalid)?;
        let resources: Vec<String> = resources
            .split(',')
            .filter(|resource| !resource.is_empty())
            .map(String::from)
            .collect();
        if service.is_empty() || resources.is_empty() {
            return Err(invalid());
        }
        Ok(Self {
            service: service.into(),
            resources,
        })
    }
}

/// The OS's services.
pub trait Services {
    /// Whether `service` is running.
    ///
    /// # Errors
    ///
    /// When `service` can't be queried.
    fn running(&self, service: &str) -> Result<bool, String>;

    /// Stops `service` and starts it again.
    ///
    /// # Errors
    ///
    /// When `service` can't be stopped or started.
    fn restart(&self, service: &str) -> Result<(), String>;
}

/// Restarts each running service in `restarts` that one of `changes`
/// configures, writing a line to `report` for each. A stopped service is left
/// stopped: it reads the new configuration whenever it next starts.
///
/// # Errors
///
/// When a service can't be queried or restarted, or the report can't be
/// written.
pub fn restart(
    services: &impl Services,
    restarts: &[Restart],
    changes: &[Change],
    report: &mut impl Write,
) -> Result<(), Error> {
    let reconfigured = restarts.iter().filter(|restart| {
        changes
            .iter()
            .any(|change| restart.resources.contains(&change.name))
    });
    for Restart { service, .. } in reconfigured {
        if services.running(service).map_err(Error::Service)? {
            writeln!(report, "dsc: restarting {service}").map_err(Error::Report)?;
            services.restart(service).map_err(Error::Service)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Restart, Services, restart};
    use crate::apply::Error;
    use crate::changes::Change;
    use std::cell::RefCell;

    /// Services named in `running` are running; the rest are stopped.
    /// Records every restart, and fails one named `failing`.
    struct FakeServices {
        running: Vec<&'static str>,
        restarted: RefCell<Vec<String>>,
    }

    impl FakeServices {
        fn running(running: &[&'static str]) -> Self {
            Self {
                running: running.to_vec(),
                restarted: RefCell::new(Vec::new()),
            }
        }
    }

    impl Services for FakeServices {
        fn running(&self, service: &str) -> Result<bool, String> {
            Ok(self.running.contains(&service))
        }

        fn restart(&self, service: &str) -> Result<(), String> {
            if service == "failing" {
                return Err("failing wouldn't stop".into());
            }
            self.restarted.borrow_mut().push(service.into());
            Ok(())
        }
    }

    fn sshd() -> Restart {
        "sshd=sshdConfig,sshdKeysOnly".parse().unwrap()
    }

    fn changed(name: &str) -> Change {
        Change {
            name: name.into(),
            properties: vec!["content".into()],
        }
    }

    #[test]
    fn parses_a_service_and_the_resources_that_configure_it() {
        assert_eq!(
            sshd(),
            Restart {
                service: "sshd".into(),
                resources: vec!["sshdConfig".into(), "sshdKeysOnly".into()],
            }
        );
    }

    #[test]
    fn rejects_a_spec_missing_its_service_or_resources() {
        for spec in ["sshd", "sshd=", "=sshdConfig"] {
            assert!(spec.parse::<Restart>().is_err(), "{spec}");
        }
    }

    #[test]
    fn restarts_a_running_service_one_of_its_resources_changed() {
        let services = FakeServices::running(&["sshd"]);
        let mut report = Vec::new();

        restart(
            &services,
            &[sshd()],
            &[changed("sshdKeysOnly")],
            &mut report,
        )
        .unwrap();

        assert_eq!(*services.restarted.borrow(), ["sshd"]);
        assert_eq!(String::from_utf8(report).unwrap(), "dsc: restarting sshd\n");
    }

    #[test]
    fn leaves_a_service_whose_resources_did_not_change() {
        let services = FakeServices::running(&["sshd"]);

        restart(
            &services,
            &[sshd()],
            &[changed("adminAuthorizedKeys")],
            &mut Vec::new(),
        )
        .unwrap();

        assert!(services.restarted.borrow().is_empty());
    }

    #[test]
    fn leaves_a_stopped_service_stopped() {
        let services = FakeServices::running(&[]);

        restart(
            &services,
            &[sshd()],
            &[changed("sshdConfig")],
            &mut Vec::new(),
        )
        .unwrap();

        assert!(services.restarted.borrow().is_empty());
    }

    #[test]
    fn fails_with_the_service_s_message_when_a_restart_fails() {
        let services = FakeServices::running(&["failing"]);
        let failing = "failing=sshdConfig".parse().unwrap();

        let error = restart(
            &services,
            &[failing],
            &[changed("sshdConfig")],
            &mut Vec::new(),
        )
        .unwrap_err();

        assert!(
            matches!(&error, Error::Service(message) if message == "failing wouldn't stop"),
            "{error:?}"
        );
    }
}
