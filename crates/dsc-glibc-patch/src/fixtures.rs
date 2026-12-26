//! ELF binaries the modules' tests build.

pub(crate) const PT_LOAD: u32 = 1;
pub(crate) const PT_INTERP: u32 = 3;

/// A 64-bit little-endian ELF header followed by one program header per
/// entry of `segments`, each pointing at its bytes after the headers.
pub(crate) fn elf(segments: &[(u32, &[u8])]) -> Vec<u8> {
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
    bytes[0x38..0x3a].copy_from_slice(&u16::try_from(segments.len()).expect("fits").to_le_bytes());
    let mut offset = HEADER + PHENT * segments.len();
    let mut data = Vec::new();
    for (kind, content) in segments {
        let mut header = vec![0u8; PHENT];
        header[..4].copy_from_slice(&kind.to_le_bytes());
        header[8..16].copy_from_slice(&u64::try_from(offset).expect("fits").to_le_bytes());
        header[32..40].copy_from_slice(&u64::try_from(content.len()).expect("fits").to_le_bytes());
        bytes.extend(header);
        data.extend_from_slice(content);
        offset += content.len();
    }
    bytes.extend(data);
    bytes
}

/// An ELF binary naming `interpreter` as its program interpreter.
pub(crate) fn naming(interpreter: &str) -> Vec<u8> {
    let mut path = interpreter.as_bytes().to_vec();
    path.push(0);
    elf(&[(PT_LOAD, b""), (PT_INTERP, &path)])
}
