//! Read and write resource-only PE32 DLLs.
//!
//! Windows XP visual styles (`.msstyles`), `shellstyle.dll` and similar files are
//! DLLs that contain no code, only a resource section. This crate parses the
//! resource tree of any PE image and writes new resource-only DLLs from scratch,
//! so themes can be built on any operating system without a Windows toolchain.
//! [`replace_resources`] changes the resources of an existing program instead.

mod read;
mod write;

pub use read::{read_image_info, read_resources, ImageInfo};
pub use write::{replace_resources, write_resource_dll, WriteOptions};

use std::cmp::Ordering;
use std::fmt;

/// Well-known resource type ids.
pub mod rt {
    pub const CURSOR: u16 = 1;
    pub const BITMAP: u16 = 2;
    pub const ICON: u16 = 3;
    pub const MENU: u16 = 4;
    pub const DIALOG: u16 = 5;
    pub const STRING: u16 = 6;
    pub const RCDATA: u16 = 10;
    pub const GROUP_CURSOR: u16 = 12;
    pub const GROUP_ICON: u16 = 14;
    pub const VERSION: u16 = 16;
    pub const HTML: u16 = 23;
    pub const MANIFEST: u16 = 24;
}

/// Neutral language id (`LANG_NEUTRAL, SUBLANG_NEUTRAL`).
pub const LANG_NEUTRAL: u16 = 0;
/// English (United States), the language Microsoft used in the XP styles.
pub const LANG_EN_US: u16 = 1033;

/// A resource type or name: either a 16-bit ordinal or a string.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ResId {
    Id(u16),
    Name(String),
}

impl ResId {
    /// Builds a string id. Windows looks resources up by upper-cased name, so
    /// names are stored upper-cased.
    pub fn name(s: &str) -> Self {
        ResId::Name(s.to_uppercase())
    }

    pub fn as_name(&self) -> Option<&str> {
        match self {
            ResId::Name(s) => Some(s),
            ResId::Id(_) => None,
        }
    }

    pub fn as_id(&self) -> Option<u16> {
        match self {
            ResId::Id(i) => Some(*i),
            ResId::Name(_) => None,
        }
    }

    /// Order used in the resource directory: named entries first, sorted by
    /// their UTF-16 code units, then ordinals ascending.
    fn directory_cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (ResId::Name(a), ResId::Name(b)) => a.encode_utf16().cmp(b.encode_utf16()),
            (ResId::Name(_), ResId::Id(_)) => Ordering::Less,
            (ResId::Id(_), ResId::Name(_)) => Ordering::Greater,
            (ResId::Id(a), ResId::Id(b)) => a.cmp(b),
        }
    }
}

impl fmt::Display for ResId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ResId::Id(i) => write!(f, "#{i}"),
            ResId::Name(s) => f.write_str(s),
        }
    }
}

impl From<u16> for ResId {
    fn from(v: u16) -> Self {
        ResId::Id(v)
    }
}

impl From<&str> for ResId {
    fn from(v: &str) -> Self {
        ResId::name(v)
    }
}

/// One leaf of the resource tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resource {
    pub kind: ResId,
    pub name: ResId,
    pub lang: u16,
    /// Code page from the data entry. Usually 0.
    pub codepage: u32,
    pub data: Vec<u8>,
}

/// All resources of an image. Order is not significant; the writer sorts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ResourceSet {
    pub resources: Vec<Resource>,
}

impl ResourceSet {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.resources.len()
    }

    pub fn is_empty(&self) -> bool {
        self.resources.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Resource> {
        self.resources.iter()
    }

    /// First resource matching type and name, any language.
    pub fn get(&self, kind: &ResId, name: &ResId) -> Option<&Resource> {
        self.resources
            .iter()
            .find(|r| &r.kind == kind && &r.name == name)
    }

    pub fn get_lang(&self, kind: &ResId, name: &ResId, lang: u16) -> Option<&Resource> {
        self.resources
            .iter()
            .find(|r| &r.kind == kind && &r.name == name && r.lang == lang)
    }

    /// All resources of one type.
    pub fn of_kind<'a>(&'a self, kind: &'a ResId) -> impl Iterator<Item = &'a Resource> + 'a {
        self.resources.iter().filter(move |r| &r.kind == kind)
    }

    /// Inserts or replaces the resource with the same type, name and language.
    pub fn set(&mut self, res: Resource) {
        if let Some(slot) = self
            .resources
            .iter_mut()
            .find(|r| r.kind == res.kind && r.name == res.name && r.lang == res.lang)
        {
            *slot = res;
        } else {
            self.resources.push(res);
        }
    }

    /// Convenience for `set` with code page 0.
    pub fn put(
        &mut self,
        kind: impl Into<ResId>,
        name: impl Into<ResId>,
        lang: u16,
        data: Vec<u8>,
    ) {
        self.set(Resource {
            kind: kind.into(),
            name: name.into(),
            lang,
            codepage: 0,
            data,
        });
    }

    /// Removes all resources of a type and name. Returns how many were removed.
    pub fn remove(&mut self, kind: &ResId, name: &ResId) -> usize {
        let before = self.resources.len();
        self.resources
            .retain(|r| !(&r.kind == kind && &r.name == name));
        before - self.resources.len()
    }

    /// Resources sorted in directory order (type, name, language).
    pub fn sorted(&self) -> Vec<&Resource> {
        let mut v: Vec<&Resource> = self.resources.iter().collect();
        v.sort_by(|a, b| {
            a.kind
                .directory_cmp(&b.kind)
                .then_with(|| a.name.directory_cmp(&b.name))
                .then_with(|| a.lang.cmp(&b.lang))
        });
        v
    }
}

/// Errors while parsing a PE image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PeError {
    NotPe(&'static str),
    Truncated(&'static str),
    BadRva(u32),
    Malformed(String),
}

impl fmt::Display for PeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PeError::NotPe(why) => write!(f, "not a PE image: {why}"),
            PeError::Truncated(what) => write!(f, "file is truncated ({what})"),
            PeError::BadRva(rva) => write!(f, "address 0x{rva:08x} lies outside every section"),
            PeError::Malformed(why) => write!(f, "malformed PE image: {why}"),
        }
    }
}

impl std::error::Error for PeError {}

/// PE checksum as computed by `CheckSumMappedFile`: 16-bit one's complement
/// style sum over the file with the checksum field treated as zero, plus the
/// file length.
pub fn pe_checksum(data: &[u8], checksum_offset: usize) -> u32 {
    let mut sum: u64 = 0;
    let mut i = 0;
    while i < data.len() {
        let word = if i + 1 < data.len() {
            u16::from_le_bytes([data[i], data[i + 1]]) as u64
        } else {
            data[i] as u64
        };
        if !(i >= checksum_offset && i < checksum_offset + 4) {
            sum += word;
            sum = (sum & 0xffff) + (sum >> 16);
        }
        i += 2;
    }
    sum = (sum & 0xffff) + (sum >> 16);
    (sum as u32).wrapping_add(data.len() as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_sort_before_ids() {
        let mut set = ResourceSet::new();
        set.put(2u16, 5u16, 0, vec![1]);
        set.put(2u16, "ZETA", 0, vec![2]);
        set.put(2u16, "ALPHA", 0, vec![3]);
        set.put("TEXTFILE", "X", 0, vec![4]);
        let order: Vec<String> = set
            .sorted()
            .iter()
            .map(|r| format!("{}/{}", r.kind, r.name))
            .collect();
        assert_eq!(order, ["TEXTFILE/X", "#2/ALPHA", "#2/ZETA", "#2/#5"]);
    }

    #[test]
    fn set_replaces_same_key() {
        let mut set = ResourceSet::new();
        set.put(2u16, "A", 1033, vec![1]);
        set.put(2u16, "a", 1033, vec![2]);
        assert_eq!(set.len(), 1);
        assert_eq!(set.get(&2u16.into(), &"A".into()).unwrap().data, vec![2]);
        assert_eq!(set.remove(&2u16.into(), &"A".into()), 1);
        assert!(set.is_empty());
    }

    #[test]
    fn checksum_skips_field_and_adds_length() {
        let data = [1u8, 0, 2, 0, 0xff, 0xff, 0xff, 0xff, 3];
        // words: 1, 2, (skipped), 3 => 6, plus length 9
        assert_eq!(pe_checksum(&data, 4), 15);
    }
}
