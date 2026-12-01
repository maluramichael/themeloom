//! The `VERSION/1` resource (`VS_VERSIONINFO`).
//!
//! Visual styles derived from Luna still say "Microsoft Corporation" and
//! "luna Theme for Windows" in their file properties. [`VersionInfo`] reads
//! that block, lets the caller change it and serializes it again in the layout
//! `rc.exe` produces:
//!
//! ```text
//! VS_VERSION_INFO            value: VS_FIXEDFILEINFO (52 bytes)
//! ├── StringFileInfo
//! │   └── 040904b0           one table per language/code page
//! │       ├── CompanyName    UTF-16 value, length counted in characters
//! │       └── ...
//! └── VarFileInfo
//!     └── Translation        value: (language, code page) pairs
//! ```
//!
//! Every block is `wLength, wValueLength, wType, szKey`, padded to 32 bits,
//! followed by the value and the 32-bit aligned children.

use std::fmt;

use themeloom_pe::{rt, ResId, Resource, LANG_EN_US};

use crate::msstyles::VisualStyle;

const FIXED_SIGNATURE: u32 = 0xFEEF_04BD;
const FIXED_STRUC_VERSION: u32 = 0x0001_0000;
const FIXED_LEN: usize = 52;
/// `VOS_NT_WINDOWS32`
const VOS_NT_WINDOWS32: u32 = 0x0004_0004;
/// `VFT_DLL`
const VFT_DLL: u32 = 2;
/// `VS_FFI_FILEFLAGSMASK`
const FILEFLAGS_MASK: u32 = 0x3F;
/// Unicode code page, the one every XP style uses.
pub const CODEPAGE_UNICODE: u16 = 1200;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VersionError {
    /// A block runs past its parent or the end of the data.
    Truncated(usize),
    /// A block has a key other than the one its position requires.
    UnexpectedKey {
        expected: &'static str,
        found: String,
    },
    /// `VS_FIXEDFILEINFO` is missing or does not start with 0xFEEF04BD.
    BadFixedInfo,
}

impl fmt::Display for VersionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VersionError::Truncated(at) => write!(f, "version resource truncated at byte {at}"),
            VersionError::UnexpectedKey { expected, found } => {
                write!(f, "version resource: expected {expected}, found {found:?}")
            }
            VersionError::BadFixedInfo => f.write_str("version resource: bad VS_FIXEDFILEINFO"),
        }
    }
}

impl std::error::Error for VersionError {}

/// `VS_FIXEDFILEINFO` without signature and structure version, which are
/// constant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixedFileInfo {
    /// Major, minor, build, revision.
    pub file_version: [u16; 4],
    pub product_version: [u16; 4],
    pub file_flags_mask: u32,
    pub file_flags: u32,
    pub file_os: u32,
    pub file_type: u32,
    pub file_subtype: u32,
    pub file_date: u64,
}

impl FixedFileInfo {
    /// A DLL for Windows NT with the same file and product version.
    pub fn dll(version: [u16; 4]) -> Self {
        FixedFileInfo {
            file_version: version,
            product_version: version,
            file_flags_mask: FILEFLAGS_MASK,
            file_flags: 0,
            file_os: VOS_NT_WINDOWS32,
            file_type: VFT_DLL,
            file_subtype: 0,
            file_date: 0,
        }
    }

    fn parse(v: &[u8]) -> Result<Self, VersionError> {
        if v.len() < FIXED_LEN || u32_at(v, 0) != FIXED_SIGNATURE {
            return Err(VersionError::BadFixedInfo);
        }
        let ver = |ms: u32, ls: u32| [(ms >> 16) as u16, ms as u16, (ls >> 16) as u16, ls as u16];
        Ok(FixedFileInfo {
            file_version: ver(u32_at(v, 8), u32_at(v, 12)),
            product_version: ver(u32_at(v, 16), u32_at(v, 20)),
            file_flags_mask: u32_at(v, 24),
            file_flags: u32_at(v, 28),
            file_os: u32_at(v, 32),
            file_type: u32_at(v, 36),
            file_subtype: u32_at(v, 40),
            file_date: (u32_at(v, 44) as u64) << 32 | u32_at(v, 48) as u64,
        })
    }

    fn encode(&self) -> Vec<u8> {
        let split = |v: [u16; 4]| {
            [
                (v[0] as u32) << 16 | v[1] as u32,
                (v[2] as u32) << 16 | v[3] as u32,
            ]
        };
        let [fms, fls] = split(self.file_version);
        let [pms, pls] = split(self.product_version);
        let mut out = Vec::with_capacity(FIXED_LEN);
        for d in [
            FIXED_SIGNATURE,
            FIXED_STRUC_VERSION,
            fms,
            fls,
            pms,
            pls,
            self.file_flags_mask,
            self.file_flags,
            self.file_os,
            self.file_type,
            self.file_subtype,
            (self.file_date >> 32) as u32,
            self.file_date as u32,
        ] {
            out.extend_from_slice(&d.to_le_bytes());
        }
        out
    }
}

/// One `StringTable`, keyed by language and code page as eight hex digits
/// (`040904b0` = US English, Unicode).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StringTable {
    pub key: String,
    /// Name/value pairs in file order.
    pub strings: Vec<(String, String)>,
}

/// The whole `VS_VERSIONINFO` block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionInfo {
    pub fixed: FixedFileInfo,
    pub string_tables: Vec<StringTable>,
    /// `(language, code page)` pairs from `VarFileInfo\Translation`.
    pub translations: Vec<(u16, u16)>,
}

impl VersionInfo {
    /// An empty US English/Unicode block for a DLL with this version. The
    /// `FileVersion` and `ProductVersion` strings are filled in.
    pub fn new(version: [u16; 4]) -> Self {
        let mut info = VersionInfo {
            fixed: FixedFileInfo::dll(version),
            string_tables: vec![StringTable {
                key: table_key(LANG_EN_US, CODEPAGE_UNICODE),
                strings: Vec::new(),
            }],
            translations: vec![(LANG_EN_US, CODEPAGE_UNICODE)],
        };
        info.set_version(version);
        info
    }

    /// Value of a string in the first table, e.g. `CompanyName`.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.string_tables
            .first()?
            .strings
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// Sets a string in every table, so the value is the same whatever
    /// language Explorer picks. Unknown names are appended.
    pub fn set(&mut self, name: &str, value: &str) {
        if self.string_tables.is_empty() {
            self.string_tables.push(StringTable {
                key: table_key(LANG_EN_US, CODEPAGE_UNICODE),
                strings: Vec::new(),
            });
        }
        for t in &mut self.string_tables {
            match t
                .strings
                .iter_mut()
                .find(|(k, _)| k.eq_ignore_ascii_case(name))
            {
                Some(slot) => slot.1 = value.to_string(),
                None => t.strings.push((name.to_string(), value.to_string())),
            }
        }
    }

    /// Sets the numeric file and product version and the matching
    /// `FileVersion` and `ProductVersion` strings.
    pub fn set_version(&mut self, version: [u16; 4]) {
        self.fixed.file_version = version;
        self.fixed.product_version = version;
        let text = format_version(version);
        self.set("FileVersion", &text);
        self.set("ProductVersion", &text);
    }

    pub fn parse(data: &[u8]) -> Result<Self, VersionError> {
        let root = Block::parse(data, 0, data.len())?;
        if !root.key.eq_ignore_ascii_case("VS_VERSION_INFO") {
            return Err(VersionError::UnexpectedKey {
                expected: "VS_VERSION_INFO",
                found: root.key,
            });
        }
        let fixed = FixedFileInfo::parse(root.value(data))?;
        let mut string_tables = Vec::new();
        let mut translations = Vec::new();
        for child in root.children(data)? {
            if child.key.eq_ignore_ascii_case("StringFileInfo") {
                for table in child.children(data)? {
                    let mut strings = Vec::new();
                    for s in table.children(data)? {
                        let value = utf16_z(s.value_text(data));
                        strings.push((s.key, value));
                    }
                    string_tables.push(StringTable {
                        key: table.key,
                        strings,
                    });
                }
            } else if child.key.eq_ignore_ascii_case("VarFileInfo") {
                for var in child.children(data)? {
                    if var.key.eq_ignore_ascii_case("Translation") {
                        translations.extend(
                            var.value(data)
                                .chunks_exact(4)
                                .map(|c| (u16_at(c, 0), u16_at(c, 2))),
                        );
                    }
                }
            }
        }
        Ok(VersionInfo {
            fixed,
            string_tables,
            translations,
        })
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let tables = self
            .string_tables
            .iter()
            .map(|t| {
                let strings = t
                    .strings
                    .iter()
                    .map(|(k, v)| {
                        // rc.exe counts characters including the terminator
                        // and writes empty strings without any value.
                        let mut value = utf16(v);
                        if !value.is_empty() {
                            value.extend_from_slice(&[0, 0]);
                        }
                        let chars = (value.len() / 2) as u16;
                        build_block(k, 1, &value, chars, &[])
                    })
                    .collect::<Vec<_>>();
                build_block(&t.key, 1, &[], 0, &strings)
            })
            .collect::<Vec<_>>();
        let mut children = Vec::new();
        if !tables.is_empty() {
            children.push(build_block("StringFileInfo", 1, &[], 0, &tables));
        }
        if !self.translations.is_empty() {
            let value: Vec<u8> = self
                .translations
                .iter()
                .flat_map(|(l, c)| [l.to_le_bytes(), c.to_le_bytes()].concat())
                .collect();
            let var = build_block("Translation", 0, &value, value.len() as u16, &[]);
            children.push(build_block("VarFileInfo", 1, &[], 0, &[var]));
        }
        let fixed = self.fixed.encode();
        build_block("VS_VERSION_INFO", 0, &fixed, fixed.len() as u16, &children)
    }
}

impl VisualStyle {
    /// The parsed `VERSION/1` resource, `None` if the style has none.
    pub fn version_info(&self) -> Option<Result<VersionInfo, VersionError>> {
        self.resources
            .of_kind(&ResId::Id(rt::VERSION))
            .next()
            .map(|r| VersionInfo::parse(&r.data))
    }

    /// Replaces the version resource. Keeps the language of an existing one
    /// (US English otherwise) and drops any further version resources, so
    /// Explorer cannot pick a stale one.
    pub fn set_version_info(&mut self, info: &VersionInfo) {
        let kind = ResId::Id(rt::VERSION);
        let (name, lang, codepage) = self
            .resources
            .of_kind(&kind)
            .next()
            .map(|r| (r.name.clone(), r.lang, r.codepage))
            .unwrap_or((ResId::Id(1), LANG_EN_US, 0));
        self.resources.resources.retain(|r| r.kind != kind);
        self.resources.set(Resource {
            kind,
            name,
            lang,
            codepage,
            data: info.to_bytes(),
        });
    }
}

/// `"6.0.2900.2180"` for `[6, 0, 2900, 2180]`.
pub fn format_version(v: [u16; 4]) -> String {
    format!("{}.{}.{}.{}", v[0], v[1], v[2], v[3])
}

/// Parses `"1.2"`, `"1.2.3"` or `"1.2.3.4"`; missing parts are 0.
pub fn parse_version(s: &str) -> Option<[u16; 4]> {
    let parts: Vec<&str> = s.trim().split('.').collect();
    if parts.is_empty() || parts.len() > 4 {
        return None;
    }
    let mut out = [0u16; 4];
    for (slot, p) in out.iter_mut().zip(&parts) {
        *slot = p.trim().parse().ok()?;
    }
    Some(out)
}

/// `"040904b0"` for US English and Unicode.
pub fn table_key(lang: u16, codepage: u16) -> String {
    format!("{lang:04x}{codepage:04x}")
}

/// One parsed block header with offsets into the resource data.
struct Block {
    key: String,
    value_len: usize,
    kind: u16,
    value_start: usize,
    children_start: usize,
    end: usize,
}

impl Block {
    fn parse(data: &[u8], start: usize, limit: usize) -> Result<Self, VersionError> {
        if start + 6 > limit {
            return Err(VersionError::Truncated(start));
        }
        let len = u16_at(data, start) as usize;
        let end = start + len;
        if len < 6 || end > limit {
            return Err(VersionError::Truncated(start));
        }
        let value_len = u16_at(data, start + 2) as usize;
        let kind = u16_at(data, start + 4);
        let mut p = start + 6;
        let mut key = Vec::new();
        loop {
            if p + 2 > end {
                return Err(VersionError::Truncated(p));
            }
            let u = u16_at(data, p);
            p += 2;
            if u == 0 {
                break;
            }
            key.push(u);
        }
        let value_start = align4(p).min(end);
        // Text values count characters, binary values bytes. Some tools write
        // bytes for text too; the terminator search below copes with both.
        let value_bytes = if kind == 1 { value_len * 2 } else { value_len };
        let children_start = align4(value_start + value_bytes).min(end);
        Ok(Block {
            key: String::from_utf16_lossy(&key),
            value_len,
            kind,
            value_start,
            children_start,
            end,
        })
    }

    fn value<'a>(&self, data: &'a [u8]) -> &'a [u8] {
        let n = if self.kind == 1 {
            self.value_len * 2
        } else {
            self.value_len
        };
        &data[self.value_start..(self.value_start + n).min(self.end)]
    }

    /// Text value up to the end of the block; the caller stops at the NUL.
    fn value_text<'a>(&self, data: &'a [u8]) -> &'a [u8] {
        if self.value_len == 0 {
            return &[];
        }
        &data[self.value_start..self.end]
    }

    fn children(&self, data: &[u8]) -> Result<Vec<Block>, VersionError> {
        let mut out = Vec::new();
        let mut p = self.children_start;
        while p + 6 <= self.end {
            let b = Block::parse(data, p, self.end)?;
            p = align4(b.end);
            out.push(b);
        }
        Ok(out)
    }
}

/// Builds one block. Children are 32-bit aligned relative to the block start;
/// since every block starts aligned, that equals alignment in the resource.
/// `wLength` covers the padding between children but not after the last one.
fn build_block(
    key: &str,
    kind: u16,
    value: &[u8],
    value_len: u16,
    children: &[Vec<u8>],
) -> Vec<u8> {
    let mut out = vec![0u8; 6];
    out.extend_from_slice(&utf16(key));
    out.extend_from_slice(&[0, 0]);
    pad4(&mut out);
    out.extend_from_slice(value);
    for c in children {
        pad4(&mut out);
        out.extend_from_slice(c);
    }
    let len = out.len() as u16;
    out[0..2].copy_from_slice(&len.to_le_bytes());
    out[2..4].copy_from_slice(&value_len.to_le_bytes());
    out[4..6].copy_from_slice(&kind.to_le_bytes());
    out
}

fn pad4(v: &mut Vec<u8>) {
    while v.len() % 4 != 0 {
        v.push(0);
    }
}

fn align4(n: usize) -> usize {
    (n + 3) & !3
}

fn utf16(s: &str) -> Vec<u8> {
    s.encode_utf16().flat_map(|u| u.to_le_bytes()).collect()
}

fn utf16_z(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .take_while(|&u| u != 0)
        .collect();
    String::from_utf16_lossy(&units)
}

fn u16_at(d: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([d[at], d[at + 1]])
}

fn u32_at(d: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]])
}

/// Copy of the style whose VERSION resource describes this theme instead of
/// the original (Microsoft's Luna strings otherwise end up in every export).
pub fn stamped(style: &VisualStyle, file_name: &str) -> VisualStyle {
    let mut out = style.clone();
    let strings = style.strings();
    let name = style
        .display_name()
        .unwrap_or_else(|| "Visual Style".into());
    let doc = |id: u32| {
        strings
            .get(&id)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    };
    // Documentation strings: 5002 company, 5003 author, 5004 copyright.
    // A modified file must not claim to come from Microsoft.
    let not_ms = |s: &String| !s.to_ascii_lowercase().contains("microsoft");
    let company = doc(5002)
        .filter(not_ms)
        .or_else(|| doc(5003).filter(not_ms))
        .unwrap_or_else(|| "Themeloom".into());
    let mut info = match style.version_info() {
        Some(Ok(v)) => v,
        _ => VersionInfo::new([1, 0, 0, 0]),
    };
    info.set("CompanyName", &company);
    info.set("FileDescription", &format!("{name} Visual Style"));
    info.set("ProductName", &name);
    info.set("InternalName", &name);
    info.set("OriginalFilename", file_name);
    info.set(
        "LegalCopyright",
        &doc(5004).filter(not_ms).unwrap_or_default(),
    );
    info.set("Comments", "Built with Themeloom");
    out.set_version_info(&info);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// Real styles are copyrighted and never in the repository; see
    /// `tests/real_styles.rs`.
    fn fixture(name: &str) -> Option<Vec<u8>> {
        let dir = std::env::var_os("THEMELOOM_FIXTURES")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../themeloom-fixtures")
            });
        std::fs::read(dir.join(name)).ok()
    }

    fn sample() -> VersionInfo {
        let mut v = VersionInfo::new([1, 2, 3, 4]);
        v.set("CompanyName", "Themeloom");
        v.set("FileDescription", "Mitternacht für Windows");
        v.set("InternalName", "mitternacht");
        v.set("LegalCopyright", "");
        v.set("OriginalFilename", "mitternacht.msstyles");
        v.set("ProductName", "Mitternacht");
        v
    }

    #[test]
    fn synthetic_roundtrip_and_layout() {
        let v = sample();
        let bytes = v.to_bytes();
        assert_eq!(bytes.len() % 4, 0, "ends on a string value plus padding");
        assert_eq!(u16_at(&bytes, 0) as usize, bytes.len());
        assert_eq!(u16_at(&bytes, 2) as usize, FIXED_LEN);
        assert_eq!(
            u32_at(&bytes, 40),
            FIXED_SIGNATURE,
            "fixed info at offset 40"
        );
        let back = VersionInfo::parse(&bytes).unwrap();
        assert_eq!(back, v);
        assert_eq!(back.get("fileversion"), Some("1.2.3.4"));
        assert_eq!(back.get("LegalCopyright"), Some(""));
        assert_eq!(back.string_tables[0].key, "040904b0");
        assert_eq!(back.translations, [(0x0409, 1200)]);
        assert_eq!(back.to_bytes(), bytes);
    }

    #[test]
    fn version_strings() {
        assert_eq!(parse_version("6.0.2900.2180"), Some([6, 0, 2900, 2180]));
        assert_eq!(parse_version("1.5"), Some([1, 5, 0, 0]));
        assert_eq!(parse_version("1.x"), None);
        assert_eq!(parse_version("1.2.3.4.5"), None);
        assert_eq!(format_version([6, 0, 2900, 2180]), "6.0.2900.2180");
    }

    #[test]
    fn rejects_garbage() {
        assert!(VersionInfo::parse(&[]).is_err());
        assert!(VersionInfo::parse(&[0xff; 8]).is_err());
        let mut b = sample().to_bytes();
        b[40] = 0; // break the signature
        assert_eq!(VersionInfo::parse(&b), Err(VersionError::BadFixedInfo));
    }

    #[test]
    fn real_styles_roundtrip() {
        let mut checked = 0;
        for name in ["luna.msstyles", "RoyalNoir.msstyles"] {
            let Some(data) = fixture(name) else {
                continue;
            };
            let mut style = VisualStyle::from_bytes(&data).unwrap();
            let original = style
                .resources
                .of_kind(&ResId::Id(rt::VERSION))
                .next()
                .unwrap()
                .clone();
            let info = VersionInfo::parse(&original.data).unwrap();
            assert!(info.get("CompanyName").is_some(), "{name}: {info:?}");
            assert!(!info.translations.is_empty(), "{name}");
            // Rebuilding reproduces the file's bytes up to trailing padding.
            let rebuilt = info.to_bytes();
            let trimmed = &original.data[..u16_at(&original.data, 0) as usize];
            assert_eq!(rebuilt, trimmed, "{name}: rebuilt bytes differ");

            let mut new = info.clone();
            new.set("CompanyName", "Themeloom");
            new.set("FileDescription", "Mitternacht");
            new.set_version([2, 0, 0, 0]);
            style.set_version_info(&new);
            let reread = VisualStyle::from_bytes(&style.to_bytes()).unwrap();
            let r = reread.version_info().unwrap().unwrap();
            assert_eq!(r, new, "{name}");
            assert_eq!(r.get("CompanyName"), Some("Themeloom"));
            assert_eq!(r.fixed.file_version, [2, 0, 0, 0]);
            let res: Vec<_> = reread.resources.of_kind(&ResId::Id(rt::VERSION)).collect();
            assert_eq!(res.len(), 1, "{name}");
            assert_eq!((res[0].lang, &res[0].name), (original.lang, &original.name));
            checked += 1;
        }
        eprintln!("version resource checked in {checked} real styles");
    }
}
