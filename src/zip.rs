//! A writer of zip archives with stored (uncompressed) entries, for the 3MF package.
//! Provenance: copied from this workspace's crates/plugin-release/src/zip.rs (CamCraftLabs,
//! Apache-2.0, our own code for the public zip format), with its error type replaced by String.

use crate::catalog::{t, tr};

const LOCAL_SIG: u32 = 0x0403_4b50;
const CENTRAL_SIG: u32 = 0x0201_4b50;
const END_SIG: u32 = 0x0605_4b50;
const VERSION: u16 = 20;
const MADE_BY: u16 = (3 << 8) | VERSION;
/// 1980-01-01 in MS-DOS date form, time 00:00.
const DOS_DATE: u16 = (1 << 5) | 1;
const FILE_ATTR: u32 = 0o100_644 << 16;

/// CRC-32 as zip uses it (reflected polynomial 0xEDB88320).
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn put16(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn put32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn size32(n: usize, what: &str) -> Result<u32, String> {
    u32::try_from(n).map_err(|_| tr!("zip.too_large_zip_without", what = what))
}

/// Writes the entries, in order, as one zip archive.
pub fn write(entries: &[(String, Vec<u8>)]) -> Result<Vec<u8>, String> {
    let count = u16::try_from(entries.len()).map_err(|_| t("zip.too_many_entries_zip"))?;
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in entries {
        let name_len =
            u16::try_from(name.len()).map_err(|_| tr!("zip.entry_name_too_long", name = name))?;
        let offset = size32(out.len(), t("zip.archive"))?;
        let size = size32(data.len(), name)?;
        let crc = crc32(data);
        put32(&mut out, LOCAL_SIG);
        put16(&mut out, VERSION);
        put16(&mut out, 0);
        put16(&mut out, 0);
        put16(&mut out, 0);
        put16(&mut out, DOS_DATE);
        put32(&mut out, crc);
        put32(&mut out, size);
        put32(&mut out, size);
        put16(&mut out, name_len);
        put16(&mut out, 0);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);

        put32(&mut central, CENTRAL_SIG);
        put16(&mut central, MADE_BY);
        put16(&mut central, VERSION);
        put16(&mut central, 0);
        put16(&mut central, 0);
        put16(&mut central, 0);
        put16(&mut central, DOS_DATE);
        put32(&mut central, crc);
        put32(&mut central, size);
        put32(&mut central, size);
        put16(&mut central, name_len);
        put16(&mut central, 0);
        put16(&mut central, 0);
        put16(&mut central, 0);
        put16(&mut central, 0);
        put32(&mut central, FILE_ATTR);
        put32(&mut central, offset);
        central.extend_from_slice(name.as_bytes());
    }
    let central_offset = size32(out.len(), t("zip.archive"))?;
    let central_size = size32(central.len(), t("zip.central_directory"))?;
    out.extend_from_slice(&central);
    put32(&mut out, END_SIG);
    put16(&mut out, 0);
    put16(&mut out, 0);
    put16(&mut out, count);
    put16(&mut out, count);
    put32(&mut out, central_size);
    put32(&mut out, central_offset);
    put16(&mut out, 0);
    Ok(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn crc32_check_value() {
        assert_eq!(super::crc32(b"123456789"), 0xCBF4_3926);
    }
}
