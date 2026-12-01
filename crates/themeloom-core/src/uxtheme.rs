//! Patch for Windows XP's `uxtheme.dll` that turns off the signature check
//! for visual styles, so XP loads styles written by Themeloom.
//!
//! Only builds whose patch was verified by disassembly are supported (see
//! docs/uxtheme-patch.md). A file is recognised by size, link timestamp,
//! the PE checksum over the whole file and the exact bytes at the patch
//! site; anything else is left alone.

use std::fmt;

/// One supported uxtheme.dll build.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Build {
    pub version: &'static str,
    pub label: &'static str,
    size: usize,
    timestamp: u32,
    original_checksum: u32,
    patched_checksum: u32,
    offset: usize,
    original: [u8; 8],
    patched: [u8; 8],
}

/// `CheckThemeFileSignature` (stdcall, one argument) returns S_OK at once:
/// `mov eax, 0 ; ret 4`.
const RET_S_OK_4: [u8; 8] = [0xB8, 0x00, 0x00, 0x00, 0x00, 0xC2, 0x04, 0x00];

pub const BUILDS: &[Build] = &[Build {
    version: "6.0.2900.5512",
    label: "Windows XP SP3",
    size: 218_624,
    timestamp: 0x4802_A11E,
    original_checksum: 0x0004_533D,
    patched_checksum: 0x0004_55D4,
    offset: 0x19925,
    original: [0x8B, 0xFF, 0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x1C],
    patched: RET_S_OK_4,
}];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Original,
    Patched,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PatchError {
    NotPe,
    /// A PE file, but not a build we know. Carries size and link timestamp.
    UnknownBuild {
        size: usize,
        timestamp: u32,
    },
    /// Known build whose bytes differ from both the original and our patch
    /// (another patcher, or a damaged file).
    Modified(&'static str),
}

impl fmt::Display for PatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PatchError::NotPe => write!(f, "not a PE file"),
            PatchError::UnknownBuild { size, timestamp } => write!(
                f,
                "unknown uxtheme.dll build ({size} bytes, timestamp {timestamp:#010x}); supported: {}",
                BUILDS
                    .iter()
                    .map(|b| format!("{} ({})", b.version, b.label))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            PatchError::Modified(v) => write!(
                f,
                "uxtheme.dll {v} was changed by something else; start from an unmodified copy"
            ),
        }
    }
}

impl std::error::Error for PatchError {}

/// Result of looking at a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Identified {
    pub build: &'static Build,
    pub state: State,
}

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    d.get(at..at + 4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// Offset of the CheckSum field in the optional header.
fn checksum_field(d: &[u8]) -> Result<usize, PatchError> {
    let pe = u32_at(d, 0x3C).ok_or(PatchError::NotPe)? as usize;
    if d.get(pe..pe + 4) != Some(b"PE\0\0") || pe + 0x5C > d.len() {
        return Err(PatchError::NotPe);
    }
    Ok(pe + 0x58)
}

fn timestamp(d: &[u8]) -> Result<u32, PatchError> {
    let pe = u32_at(d, 0x3C).ok_or(PatchError::NotPe)? as usize;
    u32_at(d, pe + 8).ok_or(PatchError::NotPe)
}

/// PE checksum as computed by `CheckSumMappedFile`: 16-bit little-endian
/// words summed with end-around carry, the checksum field counted as zero,
/// plus the file length.
pub fn pe_checksum(d: &[u8]) -> Result<u32, PatchError> {
    let field = checksum_field(d)?;
    let mut sum: u64 = 0;
    let mut i = 0;
    while i < d.len() {
        if i != field && i != field + 2 {
            let lo = d[i] as u64;
            let hi = d.get(i + 1).copied().unwrap_or(0) as u64;
            sum += lo | (hi << 8);
            sum = (sum & 0xFFFF) + (sum >> 16);
        }
        i += 2;
    }
    sum = (sum & 0xFFFF) + (sum >> 16);
    Ok((sum + d.len() as u64) as u32)
}

pub fn identify(d: &[u8]) -> Result<Identified, PatchError> {
    let ts = timestamp(d)?;
    let build = BUILDS
        .iter()
        .find(|b| b.size == d.len() && b.timestamp == ts)
        .ok_or(PatchError::UnknownBuild {
            size: d.len(),
            timestamp: ts,
        })?;
    let site = &d[build.offset..build.offset + 8];
    let sum = pe_checksum(d)?;
    let stored = u32_at(d, checksum_field(d)?).unwrap_or(0);
    let state = if site == build.original
        && sum == build.original_checksum
        && stored == build.original_checksum
    {
        State::Original
    } else if site == build.patched
        && sum == build.patched_checksum
        && stored == build.patched_checksum
    {
        State::Patched
    } else {
        return Err(PatchError::Modified(build.version));
    };
    Ok(Identified { build, state })
}

/// Patched copy of an original uxtheme.dll, with the PE checksum updated.
/// A file that is already patched comes back unchanged.
pub fn patch(d: &[u8]) -> Result<(Vec<u8>, Identified), PatchError> {
    let id = identify(d)?;
    let mut out = d.to_vec();
    if id.state == State::Original {
        let b = id.build;
        out[b.offset..b.offset + 8].copy_from_slice(&b.patched);
        let field = checksum_field(&out)?;
        let sum = pe_checksum(&out)?;
        out[field..field + 4].copy_from_slice(&sum.to_le_bytes());
    }
    let after = identify(&out)?;
    debug_assert_eq!(after.state, State::Patched);
    Ok((out, after))
}

/// Original bytes back, for undoing the patch on a copy.
pub fn unpatch(d: &[u8]) -> Result<Vec<u8>, PatchError> {
    let id = identify(d)?;
    let mut out = d.to_vec();
    if id.state == State::Patched {
        let b = id.build;
        out[b.offset..b.offset + 8].copy_from_slice(&b.original);
        let field = checksum_field(&out)?;
        let sum = pe_checksum(&out)?;
        out[field..field + 4].copy_from_slice(&sum.to_le_bytes());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Minimal fake PE of the 5512 size with the right timestamp and bytes.
    fn fake() -> Vec<u8> {
        let b = &BUILDS[0];
        let mut d = vec![0u8; b.size];
        d[0..2].copy_from_slice(b"MZ");
        d[0x3C..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        d[0x80..0x84].copy_from_slice(b"PE\0\0");
        d[0x88..0x8C].copy_from_slice(&b.timestamp.to_le_bytes());
        d[b.offset..b.offset + 8].copy_from_slice(&b.original);
        d
    }

    #[test]
    fn checksum_ignores_its_own_field() {
        let mut d = fake();
        let a = pe_checksum(&d).unwrap();
        d[0x80 + 0x58] = 0xAB;
        assert_eq!(pe_checksum(&d).unwrap(), a);
    }

    #[test]
    fn rejects_other_files() {
        assert_eq!(identify(b"hello"), Err(PatchError::NotPe));
        let mut d = fake();
        d.push(0);
        assert!(matches!(identify(&d), Err(PatchError::UnknownBuild { .. })));
        // Right build, but the checksum of a fake does not match the real file.
        assert_eq!(
            identify(&fake()),
            Err(PatchError::Modified("6.0.2900.5512"))
        );
    }

    #[test]
    fn real_dll_patches_to_the_verified_result() {
        let p = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../themeloom-fixtures/uxtheme-5512.dll");
        let Ok(orig) = std::fs::read(&p) else { return };
        assert_eq!(identify(&orig).unwrap().state, State::Original);
        let (patched, id) = patch(&orig).unwrap();
        assert_eq!(id.state, State::Patched);
        assert_eq!(&patched[0x19925..0x1992D], &RET_S_OK_4);
        let diff = orig.iter().zip(&patched).filter(|(a, b)| a != b).count();
        assert!(
            diff <= 8 + 4,
            "only patch site and checksum change ({diff})"
        );
        assert_eq!(
            patch(&patched).unwrap().0,
            patched,
            "patching twice is a no-op"
        );
        assert_eq!(unpatch(&patched).unwrap(), orig);
    }
}
