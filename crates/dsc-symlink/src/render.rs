//! The links' errors worded for dsc, which quotes them to whoever ran the
//! configuration. Kept apart from the logic, which reports only data, for
//! every binary that reports a link's failure: this crate's two and
//! `dsc-font`'s.

use crate::error::Error;

/// `error` worded for dsc.
#[must_use]
pub fn render_error(error: &Error) -> String {
    match error {
        Error::Uninspectable { path, source } => {
            format!("couldn't inspect {}: {source}", path.display())
        }
        Error::Unreadable { path, source } => format!("couldn't read {}: {source}", path.display()),
        Error::ParentUncreatable { path, source }
        | Error::StagedLinkUnwritable { path, source } => {
            format!("couldn't create {}: {source}", path.display())
        }
        Error::DirectoryInTheWay { path } => {
            format!("won't replace the directory {}", path.display())
        }
        Error::LinkKindUnknown {
            path,
            target,
            source,
        } => format!(
            "couldn't link {}: can't tell a file link from a directory link, as {} can't be read: {source}",
            path.display(),
            target.display()
        ),
        Error::StagedLinkUnrenamable { path, source } => {
            format!("couldn't replace {}: {source}", path.display())
        }
        Error::Undeletable { path, source } => {
            format!("couldn't remove {}: {source}", path.display())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::render_error;
    use crate::error::Error;
    use std::io;
    use std::path::PathBuf;

    fn denied() -> io::Error {
        io::Error::other("access denied")
    }

    #[test]
    fn words_an_uninspectable_path() {
        let error = Error::Uninspectable {
            path: PathBuf::from("agent"),
            source: denied(),
        };
        assert_eq!(
            render_error(&error),
            "couldn't inspect agent: access denied"
        );
    }

    #[test]
    fn words_an_uncreatable_directory() {
        let error = Error::ParentUncreatable {
            path: PathBuf::from("links"),
            source: denied(),
        };
        assert_eq!(render_error(&error), "couldn't create links: access denied");
    }

    #[test]
    fn words_a_link_of_unknown_kind() {
        let error = Error::LinkKindUnknown {
            path: PathBuf::from("agent"),
            target: PathBuf::from("missing"),
            source: denied(),
        };
        assert_eq!(
            render_error(&error),
            "couldn't link agent: can't tell a file link from a directory link, as missing can't be read: access denied"
        );
    }

    #[test]
    fn words_an_unstaged_link() {
        let error = Error::StagedLinkUnwritable {
            path: PathBuf::from("agent.dsc-symlink"),
            source: denied(),
        };
        assert_eq!(
            render_error(&error),
            "couldn't create agent.dsc-symlink: access denied"
        );
    }

    #[test]
    fn words_an_irreplaceable_path() {
        let error = Error::StagedLinkUnrenamable {
            path: PathBuf::from("agent"),
            source: denied(),
        };
        assert_eq!(
            render_error(&error),
            "couldn't replace agent: access denied"
        );
    }

    #[test]
    fn words_an_undeletable_link() {
        let error = Error::Undeletable {
            path: PathBuf::from("agent"),
            source: denied(),
        };
        assert_eq!(render_error(&error), "couldn't remove agent: access denied");
    }
}
