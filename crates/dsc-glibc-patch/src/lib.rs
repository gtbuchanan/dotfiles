//! The logic behind the `Dotfiles.Termux/GlibcPatch` DSC resource, which
//! keeps a glibc binary configured to run on Termux through glibc-runner's
//! loader. The Termux prefix, the machine and `grun -c` reach it through
//! `effects::Effects`.

pub mod effects;
pub mod error;
#[cfg(test)]
mod fixtures;
mod instance;
mod plan;
pub mod resource;

use crate::error::{Error, Unreadable};
use elf::ElfStream;
use elf::abi::PT_INTERP;
use elf::endian::AnyEndian;
use std::io::{Read, Seek};
use std::path::{Path, PathBuf};

/// The program interpreter an ELF binary names.
#[derive(Debug, PartialEq, Eq)]
pub enum Interpreter {
    /// A dynamically linked binary, loaded by the interpreter at this path.
    Dynamic(String),
    /// A statically linked binary, which names none and needs no patch.
    Static,
}

/// The interpreter the ELF binary `binary` names.
///
/// # Errors
///
/// When `binary` isn't an ELF binary, or can't be read.
pub fn interpreter(binary: impl Read + Seek) -> Result<Interpreter, Unreadable> {
    let mut elf = ElfStream::<AnyEndian, _>::open_stream(binary)
        .map_err(|error| Unreadable::Elf(error.to_string()))?;
    let Some(segment) = elf
        .segments()
        .iter()
        .find(|segment| segment.p_type == PT_INTERP)
        .copied()
    else {
        return Ok(Interpreter::Static);
    };
    let path = elf
        .segment_data(&segment)
        .map_err(|error| Unreadable::Interpreter(error.to_string()))?;
    let path = path.split(|byte| *byte == 0).next().unwrap_or_default();
    String::from_utf8(path.to_vec())
        .map(Interpreter::Dynamic)
        .map_err(|error| Unreadable::NotUtf8(error.to_string()))
}

/// The loader glibc-runner installs under the Termux `prefix`, for the
/// machine `arch` names as Rust's `std::env::consts::ARCH` does.
///
/// # Errors
///
/// When glibc-runner ships no loader for `arch`.
pub fn loader(prefix: &Path, arch: &str) -> Result<PathBuf, Error> {
    let name = match arch {
        "aarch64" => "ld-linux-aarch64.so.1",
        other => {
            return Err(Error::NoLoader {
                arch: other.to_owned(),
            });
        }
    };
    Ok(prefix.join("glibc").join("lib").join(name))
}

#[cfg(test)]
mod tests {
    use super::{Interpreter, interpreter, loader};
    use crate::error::{Error, Unreadable};
    use crate::fixtures::{PT_INTERP, PT_LOAD, elf};
    use std::io::Cursor;
    use std::path::Path;

    #[test]
    fn reads_a_dynamic_binary_s_interpreter() {
        let binary = elf(&[(PT_LOAD, b""), (PT_INTERP, b"/lib/ld-linux-aarch64.so.1\0")]);
        assert_eq!(
            interpreter(&mut Cursor::new(binary)),
            Ok(Interpreter::Dynamic(
                "/lib/ld-linux-aarch64.so.1".to_owned()
            ))
        );
    }

    #[test]
    fn reads_a_binary_without_an_interpreter_as_static() {
        let binary = elf(&[(PT_LOAD, b"")]);
        assert_eq!(
            interpreter(&mut Cursor::new(binary)),
            Ok(Interpreter::Static)
        );
    }

    #[test]
    fn rejects_a_file_that_is_no_elf_binary() {
        assert!(matches!(
            interpreter(&mut Cursor::new(b"#!/bin/sh\n".to_vec())),
            Err(Unreadable::Elf(_))
        ));
    }

    #[test]
    fn finds_the_aarch64_loader_under_the_prefix() {
        assert_eq!(
            loader(Path::new("/data/data/com.termux/files/usr"), "aarch64"),
            Ok("/data/data/com.termux/files/usr/glibc/lib/ld-linux-aarch64.so.1".into())
        );
    }

    #[test]
    fn rejects_a_machine_glibc_runner_has_no_loader_for() {
        assert_eq!(
            loader(Path::new("/usr"), "riscv64"),
            Err(Error::NoLoader {
                arch: "riscv64".to_owned()
            })
        );
    }
}
