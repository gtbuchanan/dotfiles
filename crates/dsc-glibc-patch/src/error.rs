//! Why a `Dotfiles.Termux/GlibcPatch` operation failed, as data, with each
//! message wording only its own part and leaving its cause to its source.

use std::io;
use std::path::PathBuf;

/// Why an operation failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// Neither `TERMUX__PREFIX` nor `PREFIX` names the Termux prefix.
    #[error("neither TERMUX__PREFIX nor PREFIX is set")]
    NoPrefix,
    /// grun couldn't be run.
    #[error("couldn't run grun")]
    GrunUnrunnable { source: io::Error },
    /// `grun -c` failed, after printing `printed` to its stderr.
    #[error("grun -c failed: {printed}")]
    GrunFailed { printed: String },
    /// glibc-runner ships no loader for the machine `arch` names.
    #[error("glibc-runner has no loader for {arch}")]
    NoLoader { arch: String },
    /// The binary at `path` couldn't be opened.
    #[error("couldn't open {}", path.display())]
    Unopenable { path: PathBuf, source: io::Error },
    /// The binary at `path` couldn't be read as ELF.
    #[error("{}", path.display())]
    Unreadable {
        path: PathBuf,
        #[source]
        why: Unreadable,
    },
    /// The binary at `path` is statically linked, with no interpreter to
    /// patch.
    #[error("{} is statically linked, with no interpreter to patch", path.display())]
    StaticallyLinked { path: PathBuf },
    /// `grun -c` left the binary at `path` naming another interpreter.
    #[error("grun -c left {} naming another interpreter", path.display())]
    Unpatched { path: PathBuf },
}

/// Why a binary couldn't be read as ELF, carrying what the reader said.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Unreadable {
    /// It isn't an ELF binary the reader can open.
    #[error("couldn't read the ELF binary: {0}")]
    Elf(String),
    /// Its interpreter segment couldn't be read.
    #[error("couldn't read the interpreter: {0}")]
    Interpreter(String),
    /// Its interpreter isn't UTF-8.
    #[error("the interpreter isn't UTF-8: {0}")]
    NotUtf8(String),
}

#[cfg(test)]
mod tests {
    use super::{Error, Unreadable};
    use std::path::PathBuf;

    #[test]
    fn words_grun_failing_with_what_it_printed() {
        let error = Error::GrunFailed {
            printed: "no space left".to_owned(),
        };
        assert_eq!(error.to_string(), "grun -c failed: no space left");
    }

    #[test]
    fn words_a_binary_it_could_not_open_with_its_path() {
        let error = Error::Unopenable {
            path: PathBuf::from("/usr/bin/tool"),
            source: std::io::Error::other("denied"),
        };
        assert_eq!(error.to_string(), "couldn't open /usr/bin/tool");
    }

    #[test]
    fn words_an_unreadable_binary_as_its_path() {
        let error = Error::Unreadable {
            path: PathBuf::from("/usr/bin/tool"),
            why: Unreadable::Elf("bad magic".to_owned()),
        };
        assert_eq!(error.to_string(), "/usr/bin/tool");
    }

    #[test]
    fn keeps_why_a_binary_is_unreadable_as_its_source() {
        let error = Error::Unreadable {
            path: PathBuf::from("/usr/bin/tool"),
            why: Unreadable::Elf("bad magic".to_owned()),
        };
        assert_eq!(
            std::error::Error::source(&error).map(ToString::to_string),
            Some("couldn't read the ELF binary: bad magic".to_owned())
        );
    }

    #[test]
    fn words_an_unreadable_interpreter() {
        assert_eq!(
            Unreadable::Interpreter("truncated".to_owned()).to_string(),
            "couldn't read the interpreter: truncated"
        );
    }

    #[test]
    fn words_an_interpreter_that_is_not_utf8() {
        assert_eq!(
            Unreadable::NotUtf8("invalid byte".to_owned()).to_string(),
            "the interpreter isn't UTF-8: invalid byte"
        );
    }

    #[test]
    fn words_a_statically_linked_binary() {
        let error = Error::StaticallyLinked {
            path: PathBuf::from("/usr/bin/tool"),
        };
        assert_eq!(
            error.to_string(),
            "/usr/bin/tool is statically linked, with no interpreter to patch"
        );
    }

    #[test]
    fn words_a_binary_grun_left_unpatched() {
        let error = Error::Unpatched {
            path: PathBuf::from("/usr/bin/tool"),
        };
        assert_eq!(
            error.to_string(),
            "grun -c left /usr/bin/tool naming another interpreter"
        );
    }
}
