//! The Explorer bar in a project: `shellstyle/<Scheme>/`, one folder per color
//! scheme, with the same kinds of files as the project itself.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use themeloom_core::pe::{rt, ResId, Resource, ResourceSet, LANG_EN_US};
use themeloom_core::version::{format_version, parse_version, VersionInfo};
use themeloom_core::{Dib, ShellStyle, UiFile};

use crate::manifest::{is_file_safe, RawResource};
use crate::{
    at, crlf, list_existing, load_bitmaps, load_raw, parse_string_id, path_for, put, raw_entries,
    read_text, remove, remove_file, save_bitmaps, save_raw, string_language, Res, SaveReport,
    BITMAP_DIR,
};

pub(crate) const SHELL_DIR: &str = "shellstyle";
const SHELL_FILE: &str = "shellstyle.toml";
const UI_DIR: &str = "uifile";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ShellManifest {
    version: String,
    #[serde(default = "english")]
    language: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    string_language: Option<u16>,
    /// `UIFILE` resources; the files are `uifile/<name>.txt`.
    uifile: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    resource: Vec<RawResource>,
    #[serde(default)]
    bitmaps: BTreeMap<String, u16>,
    #[serde(default)]
    strings: BTreeMap<String, String>,
}

fn english() -> u16 {
    LANG_EN_US
}

/// File name of a resource: numbers and names share one folder, so a name
/// that looks like a number has none.
fn stem(id: &ResId) -> Option<String> {
    match id {
        ResId::Id(i) => Some(i.to_string()),
        ResId::Name(n) => (is_file_safe(n) && n.parse::<u16>().is_err()).then(|| n.clone()),
    }
}

fn res_id(stem: &str) -> ResId {
    stem.parse().map_or_else(|_| ResId::name(stem), ResId::Id)
}

fn read_shell_manifest(path: &Path) -> Res<ShellManifest> {
    let m: ShellManifest = toml::from_str(&read_text(path)?).map_err(at(path))?;
    if m.uifile.is_empty() {
        return Err(at(path)("at least one uifile is needed"));
    }
    let names = m.uifile.iter().chain(m.bitmaps.keys());
    if let Some(n) = names.into_iter().find(|n| !is_file_safe(n)) {
        return Err(at(path)(format!("{n:?} is not a valid resource name")));
    }
    let files = m.resource.iter().map(|r| &r.file);
    if let Some(f) = files.into_iter().find(|f| !is_file_safe(&f.to_uppercase())) {
        return Err(at(path)(format!("{f:?} must be a plain file name")));
    }
    Ok(m)
}

/// Folders of the Explorer bars in the project, by upper-case scheme id.
fn folders(dir: &Path) -> Res<BTreeMap<String, PathBuf>> {
    let root = dir.join(SHELL_DIR);
    let mut out = BTreeMap::new();
    if !root.is_dir() {
        return Ok(out);
    }
    for e in fs::read_dir(&root).map_err(at(&root))? {
        let path = e.map_err(at(&root))?.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if path.is_dir() && !name.starts_with('.') {
            let name = name.to_uppercase();
            if out.insert(name, path.clone()).is_some() {
                return Err(at(&path)(
                    "another folder has the same name in different case",
                ));
            }
        }
    }
    Ok(out)
}

/// Reads the Explorer bars of all color schemes.
pub(crate) fn load_all(dir: &Path, schemes: &[String]) -> Res<BTreeMap<String, ShellStyle>> {
    let mut out = BTreeMap::new();
    for (name, path) in folders(dir)? {
        let id = schemes
            .iter()
            .find(|s| s.to_uppercase() == name)
            .ok_or_else(|| at(&path)("theme.toml has no color scheme with this id"))?;
        out.insert(id.clone(), load(&path, SHELL_FILE)?);
    }
    Ok(out)
}

/// Writes the Explorer bars and removes those the project no longer has.
pub(crate) fn save_all(
    dir: &Path,
    shells: &BTreeMap<String, ShellStyle>,
    rep: &mut SaveReport,
) -> Res<()> {
    let on_disk = folders(dir)?;
    let mut kept = BTreeSet::new();
    for (scheme, shell) in shells {
        let key = scheme.to_uppercase();
        if !is_file_safe(&key) {
            return Err(at(dir)(format!(
                "color scheme id {scheme:?} does not work as a folder name"
            )));
        }
        let path = on_disk
            .get(&key)
            .cloned()
            .unwrap_or_else(|| dir.join(SHELL_DIR).join(scheme));
        save(&path, SHELL_FILE, shell, rep)?;
        kept.insert(key);
    }
    for (key, path) in on_disk {
        if !kept.contains(&key) && path.join(SHELL_FILE).is_file() {
            clear(&path, rep)?;
        }
    }
    Ok(())
}

/// `file` is the name of the manifest.
pub(crate) fn load(dir: &Path, file: &str) -> Res<ShellStyle> {
    let toml_path = dir.join(file);
    let m = read_shell_manifest(&toml_path)?;
    let mut set = ResourceSet::new();

    let ui_dir = dir.join(UI_DIR);
    let files = list_existing(&ui_dir, "txt")?;
    if let Some(name) = m.uifile.iter().find(|n| !files.contains_key(*n)) {
        return Err(at(&ui_dir.join(format!("{name}.txt")))("file is missing"));
    }
    for (name, path) in &files {
        let text = crlf(&read_text(path)?);
        if !text.is_ascii() {
            return Err(at(path)("only ASCII characters are possible here"));
        }
        set.put("UIFILE", res_id(name), m.language, text.into_bytes());
    }
    for (name, dib) in load_bitmaps(&dir.join(BITMAP_DIR), &m.bitmaps)? {
        set.put(rt::BITMAP, res_id(&name), m.language, dib.encode());
    }

    let mut shell = ShellStyle { resources: set };
    for (id, text) in &m.strings {
        let id = parse_string_id(id).map_err(at(&toml_path))?;
        shell.set_string(id, text);
    }
    let version = parse_version(&m.version)
        .ok_or_else(|| at(&toml_path)(format!("{:?} is not a version number", m.version)))?;
    shell.set_version_info(&VersionInfo::new(version));
    for r in &mut shell.resources.resources {
        r.lang = match r.kind {
            ResId::Id(rt::STRING) => m.string_language.unwrap_or(m.language),
            _ => m.language,
        };
    }
    load_raw(dir, &m.resource, &mut shell.resources)?;
    Ok(shell)
}

pub(crate) fn save(dir: &Path, file: &str, shell: &ShellStyle, rep: &mut SaveReport) -> Res<()> {
    let toml_path = dir.join(file);
    let old = match toml_path.is_file() {
        true => Some(read_shell_manifest(&toml_path)?),
        false => None,
    };
    let (m, bitmaps, raw) = describe(shell).map_err(at(dir))?;

    let ui_dir = dir.join(UI_DIR);
    let on_disk = list_existing(&ui_dir, "txt")?;
    for name in &m.uifile {
        let file = shell.uifile(&res_id(name)).unwrap_or(UiFile::new(""));
        let text = String::from_utf8_lossy(file.as_bytes()).replace("\r\n", "\n");
        let path = path_for(&on_disk, &ui_dir, name, "txt");
        let same =
            path.is_file() && read_text(&path).is_ok_and(|old| old.replace("\r\n", "\n") == text);
        put(&path, text.as_bytes(), same, rep)?;
    }
    if let Some(old) = &old {
        let gone = old.uifile.iter().filter(|n| !m.uifile.contains(n));
        remove(gone, &on_disk, rep)?;
    }
    save_bitmaps(
        &dir.join(BITMAP_DIR),
        &bitmaps,
        old.as_ref().map(|o| &o.bitmaps),
        rep,
    )?;
    let old_raw = old.as_ref().map(|o| o.resource.as_slice());
    save_raw(dir, &m.resource, &raw, old_raw.unwrap_or_default(), rep)?;
    let text = toml::to_string(&m).map_err(at(&toml_path))?;
    put(&toml_path, text.as_bytes(), old.as_ref() == Some(&m), rep)
}

/// Removes the files [`save`] wrote. Anything else in the folder stays.
fn clear(dir: &Path, rep: &mut SaveReport) -> Res<()> {
    let toml_path = dir.join(SHELL_FILE);
    let old = read_shell_manifest(&toml_path)?;
    let (ui, bitmaps) = (dir.join(UI_DIR), dir.join(BITMAP_DIR));
    remove(old.uifile.iter(), &list_existing(&ui, "txt")?, rep)?;
    remove(old.bitmaps.keys(), &list_existing(&bitmaps, "png")?, rep)?;
    save_raw(dir, &[], &[], &old.resource, rep)?;
    remove_file(&toml_path, rep)?;
    for d in [ui, bitmaps, dir.join(crate::RAW_DIR), dir.to_path_buf()] {
        // Fails on purpose if the folder still holds something.
        let _ = fs::remove_dir(d);
    }
    Ok(())
}

type Parts = (ShellManifest, BTreeMap<String, Dib>, Vec<Resource>);

/// Separates what is stored as text and PNG from the rest.
fn describe(shell: &ShellStyle) -> Result<Parts, String> {
    let all = &shell.resources;
    let ui = ResId::name("UIFILE");
    let language = all.of_kind(&ui).next().map_or(LANG_EN_US, |r| r.lang);
    let string_lang = string_language(all).unwrap_or(language);
    let mut known = ShellStyle {
        resources: ResourceSet::new(),
    };
    let mut uifile = Vec::new();
    let mut bitmaps = BTreeMap::new();
    let mut raw = Vec::new();
    for r in all.sorted() {
        let name = stem(&r.name).filter(|_| r.lang == language);
        let is_known = match (&r.kind, name) {
            (ResId::Id(rt::VERSION), _) => true,
            (ResId::Id(rt::STRING), _) => {
                r.lang == string_lang && r.name.as_id().is_some_and(|i| i > 0)
            }
            (ResId::Id(rt::BITMAP), Some(n)) => match Dib::decode(&r.data) {
                Ok(d) => {
                    bitmaps.insert(n, d);
                    true
                }
                Err(_) => false,
            },
            (k, Some(n)) if *k == ui && is_plain_text(&r.data) => {
                uifile.push(n);
                true
            }
            _ => false,
        };
        if is_known {
            known.resources.set(r.clone());
        } else {
            raw.push(r.clone());
        }
    }
    if uifile.is_empty() {
        return Err("no UIFILE resource that can be stored as text".into());
    }
    let version = match known.version_info() {
        Some(Ok(v)) => v.fixed.file_version,
        _ => [1, 0, 0, 0],
    };
    let strings = known.strings();
    let m = ShellManifest {
        version: format_version(version),
        language,
        string_language: (string_lang != language).then_some(string_lang),
        uifile,
        resource: raw_entries(&raw),
        bitmaps: bitmaps.iter().map(|(n, d)| (n.clone(), d.bpp)).collect(),
        strings: strings
            .into_iter()
            .map(|(id, s)| (id.to_string(), s))
            .collect(),
    };
    Ok((m, bitmaps, raw))
}

/// Whether the text comes back unchanged from a file with LF line ends.
fn is_plain_text(data: &[u8]) -> bool {
    data.is_ascii() && std::str::from_utf8(data).is_ok_and(|t| !t.contains('\0') && crlf(t) == t)
}
