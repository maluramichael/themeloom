//! What a theme sets besides the visual style: wallpaper, cursors, sounds,
//! desktop icons and screen saver. `[desktop]` in `theme.toml` names the files,
//! they lie in `desktop/`.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::manifest::is_file_safe;
use crate::{at, put, remove_file, Res, SaveReport};

pub(crate) const DESKTOP_DIR: &str = "desktop";

/// Cursor roles. All but `Hand` are in the `.theme` files that ship with XP.
pub const CURSORS: [&str; 15] = [
    "Arrow",
    "Help",
    "AppStarting",
    "Wait",
    "NWPen",
    "No",
    "SizeNS",
    "SizeWE",
    "Crosshair",
    "IBeam",
    "SizeNWSE",
    "SizeNESW",
    "SizeAll",
    "UpArrow",
    "Hand",
];

/// Desktop icons: key in `theme.toml`, class id, value name in the `.theme`.
pub(crate) const ICONS: [(&str, &str, &str); 5] = [
    (
        "my_computer",
        "{20D04FE0-3AEA-1069-A2D8-08002B30309D}",
        "DefaultValue",
    ),
    (
        "my_documents",
        "{450D8FBA-AD25-11D0-98A8-0800361B1103}",
        "DefaultValue",
    ),
    (
        "network_places",
        "{208D2C60-3AEA-1069-A2D7-08002B30309D}",
        "DefaultValue",
    ),
    (
        "recycle_bin_full",
        "{645FF040-5081-101B-9F08-00AA002F954E}",
        "full",
    ),
    (
        "recycle_bin_empty",
        "{645FF040-5081-101B-9F08-00AA002F954E}",
        "empty",
    ),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Position {
    Center,
    Tile,
    #[default]
    Stretch,
}

/// The table `[desktop]`. Every value is the name of a file in `desktop/`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct DesktopTable {
    /// `.bmp` or `.jpg`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wallpaper: Option<String>,
    pub wallpaper_position: Position,
    /// `.scr`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub screen_saver: Option<String>,
    /// `.cur` or `.ani` by role, see [`CURSORS`]
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub cursors: BTreeMap<String, String>,
    /// `.wav` by event as in the registry: `SystemStart`, or with the program
    /// in front `Explorer/EmptyRecycleBin`
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub sounds: BTreeMap<String, String>,
    /// `.ico` for `my_computer`, `my_documents`, `network_places`,
    /// `recycle_bin_full` and `recycle_bin_empty`
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub icons: BTreeMap<String, String>,
}

/// The table together with the files it names.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Desktop {
    pub table: DesktopTable,
    pub files: BTreeMap<String, Vec<u8>>,
}

/// Kind of a file. Each has its own folder in the exported theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Wallpaper,
    ScreenSaver,
    Cursor,
    Sound,
    Icon,
}

impl Kind {
    pub(crate) fn folder(self) -> &'static str {
        match self {
            Kind::Wallpaper => "Wallpaper",
            Kind::ScreenSaver => "ScreenSaver",
            Kind::Cursor => "Cursors",
            Kind::Sound => "Sounds",
            Kind::Icon => "Icons",
        }
    }

    fn extensions(self) -> &'static [&'static str] {
        match self {
            Kind::Wallpaper => &["bmp", "jpg", "jpeg"],
            Kind::ScreenSaver => &["scr"],
            Kind::Cursor => &["cur", "ani"],
            Kind::Sound => &["wav"],
            Kind::Icon => &["ico"],
        }
    }
}

fn extension(file: &str) -> String {
    let ext = file.rsplit_once('.').map(|(_, e)| e).unwrap_or_default();
    ext.to_ascii_lowercase()
}

/// Whether the data is what the extension says. XP ignores such a file
/// without a word, so a renamed PNG would go unnoticed.
fn is_what_it_says(file: &str, data: &[u8]) -> bool {
    let riff = |form: &[u8]| data.starts_with(b"RIFF") && data.get(8..12) == Some(form);
    match extension(file).as_str() {
        "bmp" => data.starts_with(b"BM"),
        "jpg" | "jpeg" => data.starts_with(&[0xff, 0xd8, 0xff]),
        "scr" => data.starts_with(b"MZ"),
        "cur" => data.starts_with(&[0, 0, 2, 0]),
        "ico" => data.starts_with(&[0, 0, 1, 0]),
        "ani" => riff(b"ACON"),
        "wav" => riff(b"WAVE"),
        _ => false,
    }
}

/// Splits the key of a sound into program and event.
pub(crate) fn sound_event(key: &str) -> (&str, &str) {
    key.split_once('/').unwrap_or((".Default", key))
}

impl DesktopTable {
    /// Every file the table names.
    pub(crate) fn uses(&self) -> impl Iterator<Item = (Kind, &str)> {
        fn all(kind: Kind, m: &BTreeMap<String, String>) -> impl Iterator<Item = (Kind, &str)> {
            m.values().map(move |f| (kind, f.as_str()))
        }
        let wallpaper = self.wallpaper.iter();
        let saver = self.screen_saver.iter();
        wallpaper
            .map(|f| (Kind::Wallpaper, f.as_str()))
            .chain(saver.map(|f| (Kind::ScreenSaver, f.as_str())))
            .chain(all(Kind::Cursor, &self.cursors))
            .chain(all(Kind::Sound, &self.sounds))
            .chain(all(Kind::Icon, &self.icons))
    }

    pub(crate) fn check(&self) -> Result<(), String> {
        let mut seen: BTreeMap<String, &str> = BTreeMap::new();
        for (kind, file) in self.uses() {
            // Only ASCII is folded: 'ß' would become a harmless looking "SS".
            if !is_file_safe(&file.to_ascii_uppercase()) || file.len() > 100 {
                return Err(format!(
                    "[desktop] file {file:?} must be a plain file name in desktop/, \
                     without a folder and without umlauts or other special characters"
                ));
            }
            if !kind.extensions().contains(&extension(file).as_str()) {
                return Err(format!(
                    "[desktop] {file:?} does not work here, XP needs .{}",
                    kind.extensions().join(" or .")
                ));
            }
            let other = seen.insert(file.to_ascii_lowercase(), file);
            if other.is_some_and(|o| o != file) {
                return Err(format!(
                    "[desktop] {file:?} is also written in different case"
                ));
            }
        }
        if let Some(c) = self.cursors.keys().find(|c| !CURSORS.contains(&c.as_str())) {
            return Err(format!(
                "[desktop.cursors] unknown cursor {c:?}, use {}",
                CURSORS.join(", ")
            ));
        }
        let is_icon = |k: &String| ICONS.iter().any(|(name, ..)| name == k);
        if let Some(i) = self.icons.keys().find(|k| !is_icon(k)) {
            return Err(format!(
                "[desktop.icons] unknown icon {i:?}, use {}",
                ICONS.map(|(name, ..)| name).join(", ")
            ));
        }
        let mut events = BTreeMap::new();
        for key in self.sounds.keys() {
            let (app, event) = sound_event(key);
            let plain = |s: &str| {
                !s.is_empty()
                    && s.chars()
                        .all(|c| c.is_ascii_alphanumeric() || "._- ".contains(c))
            };
            if !plain(app) || !plain(event) {
                return Err(format!(
                    "[desktop.sounds] {key:?} is not an event, \
                     write SystemStart or Explorer/EmptyRecycleBin"
                ));
            }
            let id = format!("{app}/{event}").to_ascii_lowercase();
            if events.insert(id, ()).is_some() {
                return Err(format!("[desktop.sounds] {key:?} is listed twice"));
            }
        }
        Ok(())
    }
}

impl Desktop {
    pub(crate) fn load(dir: &Path, table: DesktopTable) -> Res<Self> {
        let mut files = BTreeMap::new();
        for (_, file) in table.uses() {
            let path = dir.join(DESKTOP_DIR).join(file);
            let data = fs::read(&path).map_err(at(&path))?;
            if !is_what_it_says(file, &data) {
                let ext = extension(file);
                return Err(at(&path)(format!("the content is not a .{ext} file")));
            }
            files.insert(file.to_string(), data);
        }
        Ok(Desktop { table, files })
    }

    /// The content of a file the table names.
    pub(crate) fn file(&self, name: &str) -> Result<&[u8], String> {
        let data = self.files.get(name).map(Vec::as_slice);
        data.ok_or_else(|| format!("[desktop] {name}: file is missing"))
    }

    /// Writes the files and removes those only the `old` table names.
    pub(crate) fn save(
        &self,
        dir: &Path,
        old: Option<&DesktopTable>,
        rep: &mut SaveReport,
    ) -> Res<()> {
        self.table.check().map_err(at(dir))?;
        let dir = dir.join(DESKTOP_DIR);
        let mut kept = BTreeMap::new();
        for (_, name) in self.table.uses() {
            if kept.insert(name.to_ascii_lowercase(), ()).is_some() {
                continue;
            }
            let path = dir.join(name);
            let data = self.file(name).map_err(at(&path))?;
            let same = fs::read(&path).is_ok_and(|d| d == data);
            put(&path, data, same, rep)?;
        }
        for (_, name) in old.into_iter().flat_map(DesktopTable::uses) {
            if !kept.contains_key(&name.to_ascii_lowercase()) {
                remove_file(&dir.join(name), rep)?;
            }
        }
        Ok(())
    }
}
