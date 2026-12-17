//! The decisions behind the `Dotfiles.Termux/GlibcPatch` DSC resource, which
//! keeps a glibc binary configured to run on Termux through glibc-runner's
//! loader. Reading the binary is pure here; running `grun -c` is the
//! caller's concern.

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
pub fn interpreter(binary: impl Read + Seek) -> Result<Interpreter, String> {
    let mut elf = ElfStream::<AnyEndian, _>::open_stream(binary)
        .map_err(|error| format!("couldn't read the ELF binary: {error}"))?;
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
        .map_err(|error| format!("couldn't read the interpreter: {error}"))?;
    let path = path.split(|byte| *byte == 0).next().unwrap_or_default();
    String::from_utf8(path.to_vec())
        .map(Interpreter::Dynamic)
        .map_err(|error| format!("the interpreter isn't UTF-8: {error}"))
}

/// The loader glibc-runner installs under the Termux `prefix`, for the
/// machine `arch` names as Rust's `std::env::consts::ARCH` does.
///
/// # Errors
///
/// When glibc-runner ships no loader for `arch`.
pub fn loader(prefix: &Path, arch: &str) -> Result<PathBuf, String> {
    let name = match arch {
        "aarch64" => "ld-linux-aarch64.so.1",
        other => return Err(format!("glibc-runner has no loader for {other}")),
    };
    Ok(prefix.join("glibc").join("lib").join(name))
}

#[cfg(test)]
mod tests {
    use super::{Interpreter, interpreter, loader};
    use std::io::Cursor;
    use std::path::Path;

    const PT_LOAD: u32 = 1;
    const PT_INTERP: u32 = 3;

    /// A 64-bit little-endian ELF header followed by one program header per
    /// entry of `segments`, each pointing at its bytes after the headers.
    fn elf(segments: &[(u32, &[u8])]) -> Vec<u8> {
        const HEADER: usize = 64;
        const PHENT: usize = 56;
        let mut bytes = vec![0u8; HEADER];
        bytes[..4].copy_from_slice(b"\x7fELF");
        bytes[4] = 2; // 64-bit
        bytes[5] = 1; // little-endian
        bytes[6] = 1; // EI_VERSION
        bytes[0x14] = 1; // e_version
        bytes[0x34..0x36].copy_from_slice(&u16::try_from(HEADER).expect("fits").to_le_bytes());
        bytes[0x20..0x28].copy_from_slice(&u64::try_from(HEADER).expect("fits").to_le_bytes());
        bytes[0x36..0x38].copy_from_slice(&u16::try_from(PHENT).expect("fits").to_le_bytes());
        bytes[0x38..0x3a]
            .copy_from_slice(&u16::try_from(segments.len()).expect("fits").to_le_bytes());
        let mut offset = HEADER + PHENT * segments.len();
        let mut data = Vec::new();
        for (kind, content) in segments {
            let mut header = vec![0u8; PHENT];
            header[..4].copy_from_slice(&kind.to_le_bytes());
            header[8..16].copy_from_slice(&u64::try_from(offset).expect("fits").to_le_bytes());
            header[32..40]
                .copy_from_slice(&u64::try_from(content.len()).expect("fits").to_le_bytes());
            bytes.extend(header);
            data.extend_from_slice(content);
            offset += content.len();
        }
        bytes.extend(data);
        bytes
    }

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
        assert!(interpreter(&mut Cursor::new(b"#!/bin/sh\n".to_vec())).is_err());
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
        assert!(loader(Path::new("/usr"), "riscv64").is_err());
    }
}
