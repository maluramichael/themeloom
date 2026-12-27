//! `theme.toml`: everything about a project that is neither text nor image.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use themeloom_core::pe::{ResId, LANG_EN_US};

use crate::desktop::DesktopTable;

/// Version of the project format this build reads and writes.
pub const FORMAT: u32 = 1;

/// Color depth XP's own styles ask for.
pub const DEFAULT_MIN_DEPTH: u16 = 15;

fn default_language() -> u16 {
    LANG_EN_US
}

fn default_min_depth() -> u16 {
    DEFAULT_MIN_DEPTH
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub format: u32,
    /// Name of the style in the Display control panel.
    pub name: String,
    /// File version, e.g. `1.0.0.0`.
    pub version: String,
    /// Windows language id of the resources.
    #[serde(default = "default_language")]
    pub language: u16,
    /// Language id of the string table, if it is a different one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub string_language: Option<u16>,
    /// Size ids, e.g. `NormalSize`.
    pub sizes: Vec<String>,
    pub scheme: Vec<Scheme>,
    pub ini: Vec<IniFile>,
    /// Resources Themeloom does not interpret, stored as they are.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub resource: Vec<RawResource>,
    /// Wallpaper, cursors, sounds, icons and screen saver of the theme.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub desktop: Option<DesktopTable>,
    /// Bits per pixel of every bitmap.
    #[serde(default)]
    pub bitmaps: BTreeMap<String, u16>,
    /// String table without the names above, by string id.
    #[serde(default)]
    pub strings: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scheme {
    pub id: String,
    /// Name of the color scheme in the Display control panel.
    pub name: String,
    /// INI resource for each size, in the order of `sizes`.
    pub ini: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IniFile {
    /// Resource name; the file is `ini/<resource>.ini`.
    pub resource: String,
    /// File name in the original source tree of the style.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub original: String,
    /// Minimum color depth of the screen.
    #[serde(default = "default_min_depth")]
    pub min_depth: u16,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawResource {
    pub kind: Key,
    pub name: Key,
    pub language: u16,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub codepage: u32,
    /// File name inside `resources/`.
    pub file: String,
}

fn is_zero(v: &u32) -> bool {
    *v == 0
}

/// Resource type or name: a number or a string.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Key {
    Id(u16),
    Name(String),
}

impl From<&ResId> for Key {
    fn from(id: &ResId) -> Self {
        match id {
            ResId::Id(i) => Key::Id(*i),
            ResId::Name(n) => Key::Name(n.clone()),
        }
    }
}

impl From<&Key> for ResId {
    fn from(k: &Key) -> Self {
        match k {
            Key::Id(i) => ResId::Id(*i),
            Key::Name(n) => ResId::Name(n.clone()),
        }
    }
}

impl Manifest {
    pub fn parse(text: &str) -> Result<Self, String> {
        // Look at the format first: a newer one may have fields we do not know.
        #[derive(Deserialize)]
        struct Head {
            format: u32,
        }
        let head: Head = toml::from_str(text).map_err(|e| e.to_string())?;
        if head.format != FORMAT {
            return Err(format!(
                "project format {} is not supported, this version reads format {FORMAT}",
                head.format
            ));
        }
        let m: Manifest = toml::from_str(text).map_err(|e| e.to_string())?;
        m.check()?;
        Ok(m)
    }

    pub fn to_text(&self) -> Result<String, String> {
        toml::to_string(self).map_err(|e| e.to_string())
    }

    fn check(&self) -> Result<(), String> {
        if self.sizes.is_empty() || self.scheme.is_empty() {
            return Err("at least one size and one [[scheme]] are needed".into());
        }
        let mut inis = BTreeSet::new();
        for i in &self.ini {
            if !is_file_safe(&i.resource) {
                return Err(format!("{:?} is not a valid resource name", i.resource));
            }
            if !inis.insert(&i.resource) {
                return Err(format!("[[ini]] {} is listed twice", i.resource));
            }
        }
        let mut schemes = BTreeSet::new();
        for s in &self.scheme {
            if !schemes.insert(s.id.to_ascii_lowercase()) {
                return Err(format!("[[scheme]] {} is listed twice", s.id));
            }
            if s.ini.len() != self.sizes.len() {
                return Err(format!(
                    "scheme {} lists {} INI files for {} sizes",
                    s.id,
                    s.ini.len(),
                    self.sizes.len()
                ));
            }
            if let Some(n) = s.ini.iter().find(|n| !inis.contains(n)) {
                return Err(format!("scheme {}: no [[ini]] entry for {n}", s.id));
            }
        }
        // Names with an embedded or missing text would shift the name lists.
        let ids = self.sizes.iter().chain(self.scheme.iter().map(|s| &s.id));
        if ids.into_iter().any(|n| n.is_empty() || n.contains('\0')) {
            return Err("scheme and size ids must not be empty".into());
        }
        for r in &self.resource {
            if !is_file_safe(&r.file.to_uppercase()) {
                return Err(format!(
                    "[[resource]] file {:?} must be a plain file name",
                    r.file
                ));
            }
        }
        if let Some(n) = self.bitmaps.keys().find(|n| !is_file_safe(n)) {
            return Err(format!("{n:?} is not a valid bitmap name"));
        }
        self.desktop.as_ref().map_or(Ok(()), DesktopTable::check)
    }
}

/// Whether an upper-case resource name works as a file name on every system
/// and cannot point outside its folder.
pub fn is_file_safe(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default();
    let device = matches!(stem, "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.as_bytes()[3].is_ascii_digit());
    !name.is_empty()
        && name.len() <= 150
        && !device
        && !name.starts_with(['.', ' ', '-'])
        && !name.ends_with(['.', ' '])
        && name
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || "_-.() +$#@~&,".contains(c))
}
