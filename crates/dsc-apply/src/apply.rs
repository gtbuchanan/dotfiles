//! Applying a document through `dsc`, and reporting what changed.

use crate::changes::{Change, changes};
use std::io::Write;
use std::path::Path;

/// Runs `dsc config set`.
pub trait Dsc {
    /// `dsc config set`'s standard output for `document`.
    ///
    /// # Errors
    ///
    /// When `dsc` can't run or exits unsuccessfully, saying which.
    fn set(&self, document: &Path) -> Result<String, String>;
}

/// Why an apply failed.
#[derive(Debug)]
pub enum Error {
    /// `dsc` couldn't run, or failed.
    Dsc(String),
    /// `dsc` succeeded but wrote something other than its results.
    Output(serde_json::Error),
    /// The report couldn't be written.
    Report(std::io::Error),
    /// A service couldn't be queried or restarted.
    Service(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Dsc(message) | Self::Service(message) => f.write_str(message),
            Self::Output(error) => write!(f, "dsc's output isn't its results: {error}"),
            Self::Report(error) => write!(f, "couldn't write the report: {error}"),
        }
    }
}

/// Applies `document` through `dsc`, and writes a line to `report` for each
/// resource that changed, naming the properties that moved.
///
/// # Errors
///
/// When `dsc` fails, writes something other than its results, or the report
/// can't be written.
pub fn apply(
    dsc: &impl Dsc,
    document: &Path,
    report: &mut impl Write,
) -> Result<Vec<Change>, Error> {
    let output = dsc.set(document).map_err(Error::Dsc)?;
    let changes = changes(&output).map_err(Error::Output)?;
    for change in &changes {
        writeln!(
            report,
            "dsc: {} changed {}",
            change.name,
            change.properties.join(", ")
        )
        .map_err(Error::Report)?;
    }
    Ok(changes)
}

#[cfg(test)]
mod tests {
    use super::{Dsc, Error, apply};
    use crate::changes::output;
    use std::cell::RefCell;
    use std::path::{Path, PathBuf};

    /// A `dsc` that answers every run with `answer`, and records the
    /// documents it was given.
    struct FakeDsc {
        answer: Result<String, String>,
        documents: RefCell<Vec<PathBuf>>,
    }

    impl FakeDsc {
        fn answering(answer: Result<String, String>) -> Self {
            Self {
                answer,
                documents: RefCell::new(Vec::new()),
            }
        }
    }

    impl Dsc for FakeDsc {
        fn set(&self, document: &Path) -> Result<String, String> {
            self.documents.borrow_mut().push(document.to_path_buf());
            self.answer.clone()
        }
    }

    /// What `apply` wrote to its report with `dsc` answering `answer`.
    fn report(answer: Result<String, String>) -> String {
        let mut report = Vec::new();
        apply(
            &FakeDsc::answering(answer),
            Path::new("admin.dsc.yaml"),
            &mut report,
        )
        .unwrap();
        String::from_utf8(report).unwrap()
    }

    #[test]
    fn hands_dsc_the_document() {
        let dsc = FakeDsc::answering(Ok(output(&[])));

        apply(&dsc, Path::new("admin.dsc.yaml"), &mut Vec::new()).unwrap();

        assert_eq!(*dsc.documents.borrow(), [PathBuf::from("admin.dsc.yaml")]);
    }

    #[test]
    fn reports_a_line_per_changed_resource() {
        let output = output(&[
            ("keys", &["content", "_exist"]),
            ("acl", &["accessControlList"]),
        ]);

        assert_eq!(
            report(Ok(output)),
            "dsc: keys changed content, _exist\ndsc: acl changed accessControlList\n"
        );
    }

    #[test]
    fn reports_nothing_when_nothing_changed() {
        assert_eq!(report(Ok(output(&[("keys", &[])]))), "");
    }

    #[test]
    fn fails_with_dsc_s_message_when_dsc_fails() {
        let dsc = FakeDsc::answering(Err("dsc exited with code 2".into()));

        let error = apply(&dsc, Path::new("admin.dsc.yaml"), &mut Vec::new()).unwrap_err();

        assert!(
            matches!(&error, Error::Dsc(message) if message == "dsc exited with code 2"),
            "{error:?}"
        );
    }
}
