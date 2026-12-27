//! ZIP files that only depend on their content: no dates, no attributes,
//! entries in the order of their names. XP's own ZIP folders open them.
//! Format: <https://pkware.cachefly.net/webdocs/casestudies/APPNOTE.TXT>

use std::collections::BTreeMap;
use std::io::Write;

use flate2::write::DeflateEncoder;
use flate2::{Compression, Crc};

/// 1980-01-01, the first day a ZIP file can express.
const DATE: u16 = 0x0021;
/// Version 2.0: deflate and folders.
const VERSION: u16 = 20;

/// Packs files by path. Paths are ASCII and use `/`.
pub(crate) fn write(files: &BTreeMap<String, Vec<u8>>) -> Result<Vec<u8>, String> {
    let too_big = |_| "too big for a ZIP file".to_string();
    let size = |n: usize| u32::try_from(n).map_err(too_big);
    let mut out = Vec::new();
    let mut directory = Vec::new();
    for (path, data) in files {
        let mut crc = Crc::new();
        crc.update(data);
        let mut enc = DeflateEncoder::new(Vec::new(), Compression::best());
        enc.write_all(data).map_err(|e| e.to_string())?;
        let packed = enc.finish().map_err(|e| e.to_string())?;
        let (method, body) = match packed.len() < data.len() {
            true => (8u16, &packed),
            false => (0, data),
        };
        // The part both headers share.
        let mut common = Vec::new();
        for v in [VERSION, 0, method, 0, DATE] {
            common.extend(v.to_le_bytes());
        }
        for v in [crc.sum(), size(body.len())?, size(data.len())?] {
            common.extend(v.to_le_bytes());
        }
        let name_len = u16::try_from(path.len()).map_err(too_big)?;
        common.extend(name_len.to_le_bytes());
        common.extend(0u16.to_le_bytes());

        directory.extend(b"PK\x01\x02");
        directory.extend(VERSION.to_le_bytes());
        directory.extend(&common);
        // Comment, disk, attributes.
        directory.extend([0; 10]);
        directory.extend(size(out.len())?.to_le_bytes());
        directory.extend(path.as_bytes());

        out.extend(b"PK\x03\x04");
        out.extend(common);
        out.extend(path.as_bytes());
        out.extend(body);
    }
    let count = u16::try_from(files.len()).map_err(too_big)?;
    let start = size(out.len())?;
    let length = size(directory.len())?;
    out.extend(directory);
    out.extend(b"PK\x05\x06\0\0\0\0");
    out.extend(count.to_le_bytes());
    out.extend(count.to_le_bytes());
    out.extend(length.to_le_bytes());
    out.extend(start.to_le_bytes());
    out.extend([0, 0]);
    Ok(out)
}
