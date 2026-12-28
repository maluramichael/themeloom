//! Project folders: a visual style as text and PNG files, made for git.
//!
//! | Path | Content |
//! |---|---|
//! | `theme.toml` | names, schemes, sizes, string table, bitmap depths |
//! | `ini/<RESOURCE>.ini` | properties, UTF-8 with LF |
//! | `bitmaps/<RESOURCE>.png` | images in the PNG type that matches the bitmap |
//! | `resources/` | resources Themeloom does not interpret |
//! | `desktop/` | wallpaper, cursors, sounds, icons and screen saver, named in `[desktop]` of `theme.toml` |
//! | `shellstyle/<Scheme>/` | Explorer bar of a color scheme (`shellstyle.dll`): `shellstyle.toml`, `uifile/*.txt`, `bitmaps/`, `resources/` |
//! | `logonui/` | logon screen: the same files with `logonui.toml`, and the program `logonui.exe` without them |
//!
//! Loading a saved project gives the same resources again. The one exception
//! is `VERSION`, of which only the number is kept: its strings are written
//! anew for every style.

mod desktop;
mod files;
mod generate;
mod image;
mod logon;
mod manifest;
mod package;
mod shell;
mod zip;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

pub use desktop::{Desktop, DesktopTable, Position, Slot, CURSORS};
pub use files::ExportReport;
pub use generate::{Look, MAX_RADIUS};
pub use image::{decode_png, encode_png, fit_depth};
use manifest::{is_file_safe, DEFAULT_MIN_DEPTH};
pub use manifest::{IniFile, Key, Manifest, RawResource, Scheme, FORMAT};
pub use package::Package;

use themeloom_core::msstyles::encode_name_list;
use themeloom_core::pe::{rt, ResId, Resource, ResourceSet, LANG_EN_US};
use themeloom_core::version::{format_version, parse_version, stamped, VersionInfo};
use themeloom_core::{
    Adjust, Dib, IniDoc, LogonUi, RecolorReport, ShellReport, ShellStyle, VisualStyle,
};

pub const MANIFEST_FILE: &str = "theme.toml";
const INI_DIR: &str = "ini";
const BITMAP_DIR: &str = "bitmaps";
const RAW_DIR: &str = "resources";
const PACKTHEM_XP: [u8; 2] = [3, 0];

const GIT_ATTRIBUTES: &str = "\
*.toml text eol=lf
*.ini text eol=lf
*.txt text eol=lf
*.png binary
*.bin binary
*.exe binary
resources/* binary
desktop/* binary
";

/// What went wrong, and in which file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectError {
    pub path: PathBuf,
    pub message: String,
}

impl fmt::Display for ProjectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path.display(), self.message)
    }
}

impl std::error::Error for ProjectError {}

type Res<T> = Result<T, ProjectError>;

fn at<E: fmt::Display>(path: &Path) -> impl FnOnce(E) -> ProjectError + '_ {
    move |e| ProjectError {
        path: path.to_path_buf(),
        message: e.to_string(),
    }
}

/// Files touched by [`Project::save`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SaveReport {
    pub written: Vec<PathBuf>,
    pub removed: Vec<PathBuf>,
    pub unchanged: usize,
}

/// A theme project in memory.
#[derive(Clone, Debug)]
pub struct Project {
    pub style: VisualStyle,
    /// Explorer bars by color scheme id. Schemes without one use whatever XP
    /// falls back to.
    pub shell: BTreeMap<String, ShellStyle>,
    /// Wallpaper, cursors, sounds and so on. `None` if the source cannot say,
    /// as with a style file: saving into a project then keeps what is there.
    pub desktop: Option<Desktop>,
    /// The logon screen, one for all color schemes. Saving a project without
    /// one keeps the one in the folder.
    pub logon: Option<LogonUi>,
}

/// What [`Project::recolor_scheme`] changed.
#[derive(Clone, Debug, PartialEq)]
pub struct Recolored {
    pub style: RecolorReport,
    /// The Explorer bar of the scheme.
    pub shell: Option<ShellReport>,
    pub logon: Option<ShellReport>,
}

impl Project {
    pub fn new(style: VisualStyle) -> Self {
        Project {
            style,
            shell: BTreeMap::new(),
            desktop: None,
            logon: None,
        }
    }

    /// The Explorer bar of a color scheme.
    pub fn shell_of(&self, scheme: &str) -> Option<&ShellStyle> {
        let mut all = self.shell.iter();
        all.find(|(id, _)| id.eq_ignore_ascii_case(scheme))
            .map(|(_, s)| s)
    }

    /// Recolors one color scheme of the style and its Explorer bar. The logon
    /// screen goes with the first scheme, the one an exported theme starts with.
    pub fn recolor_scheme(&mut self, scheme: &str, adjust: &Adjust) -> Result<Recolored, String> {
        let style = self.style.recolor_scheme(scheme, adjust);
        let style = style.map_err(|e| e.to_string())?;
        let shell = self
            .shell
            .iter_mut()
            .find(|(id, _)| id.eq_ignore_ascii_case(scheme))
            .map(|(_, s)| s.recolor(adjust));
        let schemes = self.style.color_names();
        let is_first = schemes
            .first()
            .is_some_and(|id| id.eq_ignore_ascii_case(scheme));
        let logon = self.logon.as_mut().filter(|_| is_first);
        Ok(Recolored {
            style,
            shell,
            logon: logon.map(|l| l.recolor(adjust)),
        })
    }

    /// Whether `dir` is a project folder.
    pub fn exists(dir: &Path) -> bool {
        dir.join(MANIFEST_FILE).is_file()
    }

    pub fn load(dir: &Path) -> Res<Self> {
        let toml_path = dir.join(MANIFEST_FILE);
        let m = read_manifest(&toml_path)?;
        let mut style = VisualStyle {
            resources: ResourceSet::new(),
            was_signed: false,
        };

        let ini_dir = dir.join(INI_DIR);
        let inis = list(&ini_dir, "ini")?;
        let listed = m.ini.iter().map(|i| i.resource.as_str());
        for name in listed.chain(["THEMES_INI"]) {
            if !inis.contains_key(name) {
                let path = ini_dir.join(format!("{name}.ini"));
                return Err(at(&path)("file is missing"));
            }
        }
        for (name, path) in &inis {
            let text = read_text(path)?;
            style.set_ini(name, &IniDoc::parse(&crlf(&text)));
        }

        for (name, dib) in load_bitmaps(&dir.join(BITMAP_DIR), &m.bitmaps)? {
            style.set_bitmap(&name, &dib);
        }

        let mut style = finish_style(style, &m).map_err(at(&toml_path))?;
        load_raw(dir, &m.resource, &mut style.resources)?;
        style.variants().map_err(at(&toml_path))?;
        let shell = shell::load_all(dir, &style.color_names())?;
        let desktop = Some(Desktop::load(dir, m.desktop.unwrap_or_default())?);
        Ok(Project {
            style,
            shell,
            desktop,
            logon: logon::load(dir)?,
        })
    }

    /// Writes the project. In an existing project only files whose content
    /// changed are touched, and files of resources that are gone are removed.
    pub fn save(&self, dir: &Path) -> Res<SaveReport> {
        let toml_path = dir.join(MANIFEST_FILE);
        let old = if Self::exists(dir) {
            Some(read_manifest(&toml_path)?)
        } else {
            None
        };
        let (known, raw) = split(&self.style.resources);
        let known = VisualStyle {
            resources: known,
            was_signed: false,
        };
        let mut m = describe(&known, &raw).map_err(at(dir))?;
        let mut rep = SaveReport::default();
        let old_desktop = old.as_ref().and_then(|o| o.desktop.as_ref());
        m.desktop = match &self.desktop {
            Some(d) => {
                d.save(dir, old_desktop, &mut rep)?;
                Some(d.table.clone()).filter(|t| *t != DesktopTable::default())
            }
            None => old_desktop.cloned(),
        };

        let ini_dir = dir.join(INI_DIR);
        let on_disk = list_existing(&ini_dir, "ini")?;
        let mut names: BTreeSet<String> = BTreeSet::new();
        for r in known.resources.of_kind(&ResId::name("TEXTFILE")) {
            let Some(name) = r.name.as_name() else {
                continue;
            };
            let text = IniDoc::from_utf16le(&r.data)
                .to_text()
                .replace("\r\n", "\n");
            let path = path_for(&on_disk, &ini_dir, name, "ini");
            let same = path.is_file() && read_text(&path)?.replace("\r\n", "\n") == text;
            put(&path, text.as_bytes(), same, &mut rep)?;
            names.insert(name.to_string());
        }
        if let Some(old) = &old {
            let gone = old.ini.iter().map(|i| &i.resource);
            remove(gone.filter(|n| !names.contains(*n)), &on_disk, &mut rep)?;
        }

        let mut bitmaps = BTreeMap::new();
        for name in m.bitmaps.keys() {
            bitmaps.insert(name.clone(), known.bitmap(name).map_err(at(dir))?);
        }
        let old_depths = old.as_ref().map(|o| &o.bitmaps);
        save_bitmaps(&dir.join(BITMAP_DIR), &bitmaps, old_depths, &mut rep)?;
        let old_raw = old.as_ref().map(|o| o.resource.as_slice());
        let old_raw = old_raw.unwrap_or_default();
        save_raw(dir, &m.resource, &raw, old_raw, &mut rep)?;
        shell::save_all(dir, &self.shell, &mut rep)?;
        if let Some(l) = &self.logon {
            logon::save(dir, l, &mut rep)?;
        }

        if old.is_none() {
            let path = dir.join(".gitattributes");
            if !path.exists() {
                put(&path, GIT_ATTRIBUTES.as_bytes(), false, &mut rep)?;
            }
        }
        // Last, so an interrupted first save does not look like a project.
        let text = m.to_text().map_err(at(&toml_path))?;
        put(
            &toml_path,
            text.as_bytes(),
            old.as_ref() == Some(&m),
            &mut rep,
        )?;
        Ok(rep)
    }
}

/// Separates what the project stores as text and PNG from the rest.
fn split(all: &ResourceSet) -> (ResourceSet, Vec<Resource>) {
    let textfile = ResId::name("TEXTFILE");
    let lang = all
        .get(&textfile, &ResId::name("THEMES_INI"))
        .map_or(LANG_EN_US, |r| r.lang);
    let string_lang = string_language(all).unwrap_or(lang);
    let mut known = ResourceSet::new();
    let mut raw = Vec::new();
    for r in all.sorted() {
        let named = r.name.as_name().is_some_and(is_file_safe);
        let is_known = match &r.kind {
            ResId::Id(rt::STRING) => r.lang == string_lang && r.name.as_id().is_some_and(|i| i > 0),
            ResId::Id(rt::VERSION) => true,
            _ if r.lang != lang => false,
            ResId::Id(rt::BITMAP) => named && Dib::decode(&r.data).is_ok(),
            ResId::Name(k) => match k.as_str() {
                "TEXTFILE" => named,
                "COLORNAMES" | "SIZENAMES" | "FILERESNAMES" | "ORIGFILENAMES" | "MINDEPTH" => {
                    r.name == ResId::Id(1)
                }
                "PACKTHEM_VERSION" => r.name == ResId::Id(1) && r.data == PACKTHEM_XP,
                "COMBODATA" => r.name == ResId::name("COMBO"),
                _ => false,
            },
            _ => false,
        };
        if is_known {
            known.set(r.clone());
        } else {
            raw.push(r.clone());
        }
    }
    (known, raw)
}

fn string_language(all: &ResourceSet) -> Option<u16> {
    all.of_kind(&ResId::Id(rt::STRING)).map(|r| r.lang).min()
}

fn describe(style: &VisualStyle, raw: &[Resource]) -> Result<Manifest, String> {
    let e = |e: themeloom_core::msstyles::StyleError| e.to_string();
    let variants = style.variants().map_err(e)?;
    let schemes = style.color_names();
    let mut strings = style.strings();
    let themes = style.themes_ini();

    let name = strings
        .remove(&5000)
        .or_else(|| themes.get("documentation", "DisplayName"))
        .unwrap_or_default();
    let scheme = schemes
        .iter()
        .enumerate()
        .map(|(i, id)| Scheme {
            id: id.clone(),
            name: strings
                .remove(&(1000 + i as u32))
                .or_else(|| themes.get(&format!("ColorScheme.{id}"), "DisplayName"))
                .unwrap_or_else(|| id.clone()),
            ini: variants
                .iter()
                .filter(|v| v.color == *id)
                .map(|v| v.resource.clone())
                .collect(),
        })
        .collect();

    let list = |kind: &str| {
        style
            .resources
            .get(&ResId::name(kind), &ResId::Id(1))
            .map(|r| units(&r.data))
            .unwrap_or_default()
    };
    let originals: Vec<String> = list("ORIGFILENAMES")
        .split(|&u| u == 0)
        .map(String::from_utf16_lossy)
        .collect();
    let depths = list("MINDEPTH");
    let ini = style
        .file_res_names()
        .into_iter()
        .enumerate()
        .map(|(i, resource)| IniFile {
            resource,
            original: originals.get(i).cloned().unwrap_or_default(),
            min_depth: match depths.get(i) {
                Some(&d) if d > 0 => d,
                _ => DEFAULT_MIN_DEPTH,
            },
        })
        .collect();

    let mut bitmaps = BTreeMap::new();
    for n in style.bitmap_names() {
        let depth = style.bitmap(&n).map_err(e)?.bpp;
        bitmaps.insert(n, depth);
    }
    let version = match style.version_info() {
        Some(Ok(v)) => v.fixed.file_version,
        _ => [1, 0, 0, 0],
    };
    let language = style
        .resources
        .get(&ResId::name("TEXTFILE"), &ResId::name("THEMES_INI"))
        .ok_or("missing TEXTFILE/THEMES_INI")?
        .lang;
    let m = Manifest {
        format: FORMAT,
        name,
        version: format_version(version),
        language,
        string_language: string_language(&style.resources).filter(|l| *l != language),
        sizes: style.size_names(),
        scheme,
        ini,
        resource: raw_entries(raw),
        desktop: None,
        bitmaps,
        strings: strings
            .into_iter()
            .map(|(id, s)| (id.to_string(), s))
            .collect(),
    };
    // Never write a project that cannot be read again.
    Manifest::parse(&m.to_text()?)
}

fn raw_entries(raw: &[Resource]) -> Vec<RawResource> {
    let mut taken = BTreeSet::new();
    raw.iter()
        .enumerate()
        .map(|(i, r)| {
            let mut file = format!("{}_{}_{}.bin", r.kind, r.name, r.lang).replace('#', "");
            if !is_file_safe(&file.to_uppercase()) || !taken.insert(file.to_uppercase()) {
                file = format!("resource-{i}.bin");
                taken.insert(file.to_uppercase());
            }
            RawResource {
                kind: (&r.kind).into(),
                name: (&r.name).into(),
                language: r.lang,
                codepage: r.codepage,
                file,
            }
        })
        .collect()
}

/// Adds everything that follows from the manifest: name lists, strings, names
/// and version info.
fn finish_style(mut style: VisualStyle, m: &Manifest) -> Result<VisualStyle, String> {
    put_name_lists(&mut style, m);
    for (id, text) in &m.strings {
        style.set_string(parse_string_id(id)?, text);
    }
    apply_names(&mut style, m)?;
    let version = parse_version(&m.version)
        .ok_or_else(|| format!("{:?} is not a version number", m.version))?;
    style.set_version_info(&VersionInfo::new(version));
    style = stamped(&style, "");
    let strings = ResId::Id(rt::STRING);
    for r in &mut style.resources.resources {
        r.lang = match &r.kind {
            k if *k == strings => m.string_language.unwrap_or(m.language),
            _ => m.language,
        };
    }
    Ok(style)
}

/// The lists `packthem` derives from `THEMES_INI`: which INI belongs to which
/// color scheme and size.
fn put_name_lists(style: &mut VisualStyle, m: &Manifest) {
    let mut put = |kind: &str, name: ResId, data: Vec<u8>| {
        style.resources.put(kind, name, m.language, data);
    };
    let one = || ResId::Id(1);
    let schemes: Vec<String> = m.scheme.iter().map(|s| s.id.clone()).collect();
    let files: Vec<String> = m.ini.iter().map(|i| i.resource.clone()).collect();
    // An empty entry would end the list early.
    let originals: Vec<String> = m
        .ini
        .iter()
        .map(|i| match i.original.is_empty() {
            true => format!("{}.ini", i.resource),
            false => i.original.clone(),
        })
        .collect();
    let mut combo = vec![schemes.len() as u16, m.sizes.len() as u16];
    for size in 0..m.sizes.len() {
        for s in &m.scheme {
            let file = files.iter().position(|f| *f == s.ini[size]);
            combo.push(file.unwrap_or_default() as u16);
        }
    }
    let depths = m.ini.iter().map(|i| i.min_depth).chain([0]).collect();
    put("COLORNAMES", one(), encode_name_list(&schemes));
    put("SIZENAMES", one(), encode_name_list(&m.sizes));
    put("FILERESNAMES", one(), encode_name_list(&files));
    put("ORIGFILENAMES", one(), encode_name_list(&originals));
    put("COMBODATA", ResId::name("COMBO"), bytes(combo));
    put("MINDEPTH", one(), bytes(depths));
    let has_packthem = m
        .resource
        .iter()
        .any(|r| r.kind == Key::Name("PACKTHEM_VERSION".into()));
    if !has_packthem {
        put("PACKTHEM_VERSION", one(), PACKTHEM_XP.to_vec());
    }
}

/// Names live in `theme.toml` and win over the ones in `THEMES_INI`.
fn apply_names(style: &mut VisualStyle, m: &Manifest) -> Result<(), String> {
    let themes = style.themes_ini();
    if themes.get("documentation", "DisplayName").as_ref() == Some(&m.name) {
        style.set_string(5000, &m.name);
    } else {
        style.set_display_name(&m.name);
    }
    for (i, s) in m.scheme.iter().enumerate() {
        let in_ini = themes.get(&format!("ColorScheme.{}", s.id), "DisplayName");
        if in_ini.as_ref() == Some(&s.name) {
            style.set_string(1000 + i as u32, &s.name);
        } else {
            style
                .set_color_display_name(&s.id, &s.name)
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn parse_string_id(id: &str) -> Result<u32, String> {
    id.parse::<u16>()
        .map(u32::from)
        .map_err(|_| format!("[strings] {id:?} is not a string id (0 to 65535)"))
}

fn units(data: &[u8]) -> Vec<u16> {
    data.chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect()
}

fn bytes(units: Vec<u16>) -> Vec<u8> {
    units.into_iter().flat_map(u16::to_le_bytes).collect()
}

fn crlf(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\n', "\r\n")
}

/// The bitmap as it comes back from a PNG: palette entries for every index.
fn padded(dib: &Dib) -> Dib {
    let mut d = dib.clone();
    let used = d.indices.iter().max().map_or(0, |&m| m as usize + 1);
    if d.is_palettized() && d.palette.len() < used {
        d.palette.resize(used, [0, 0, 0, 255]);
    }
    d
}

fn read_manifest(path: &Path) -> Res<Manifest> {
    Manifest::parse(&read_text(path)?).map_err(at(path))
}

/// UTF-8 text without the byte order mark Notepad adds.
fn read_text(path: &Path) -> Res<String> {
    let data = fs::read(path).map_err(at(path))?;
    let text = String::from_utf8(data).map_err(|_| at(path)("not UTF-8 text"))?;
    Ok(match text.strip_prefix('\u{feff}') {
        Some(t) => t.to_string(),
        None => text,
    })
}

fn read_bitmap(path: &Path, depth: Option<u16>) -> Res<Dib> {
    let data = fs::read(path).map_err(at(path))?;
    let dib = decode_png(&data).map_err(at(path))?;
    match depth {
        Some(d) => fit_depth(dib, d).map_err(at(path)),
        None => Ok(dib),
    }
}

/// The PNGs of a folder by resource name. Every one in `depths` has to be there.
fn load_bitmaps(dir: &Path, depths: &BTreeMap<String, u16>) -> Res<Vec<(String, Dib)>> {
    let files = list_if(dir, "png", !depths.is_empty())?;
    if let Some(name) = depths.keys().find(|n| !files.contains_key(*n)) {
        return Err(at(&dir.join(format!("{name}.png")))("file is missing"));
    }
    files
        .into_iter()
        .map(|(name, path)| {
            let dib = read_bitmap(&path, depths.get(&name).copied())?;
            Ok((name, dib))
        })
        .collect()
}

fn save_bitmaps(
    dir: &Path,
    bitmaps: &BTreeMap<String, Dib>,
    old: Option<&BTreeMap<String, u16>>,
    rep: &mut SaveReport,
) -> Res<()> {
    let on_disk = list_existing(dir, "png")?;
    for (name, dib) in bitmaps {
        let path = path_for(&on_disk, dir, name, "png");
        let depth = old.and_then(|o| o.get(name).copied());
        // An unreadable file is simply replaced.
        let same = path.is_file()
            && read_bitmap(&path, depth).is_ok_and(|d| d == padded(dib) || d == *dib);
        let png = if same {
            Vec::new()
        } else {
            encode_png(dib).map_err(at(&path))?
        };
        put(&path, &png, same, rep)?;
    }
    let gone = old.into_iter().flat_map(|o| o.keys());
    remove(gone.filter(|n| !bitmaps.contains_key(*n)), &on_disk, rep)
}

/// Reads the resources stored as they are into `set`.
fn load_raw(dir: &Path, entries: &[RawResource], set: &mut ResourceSet) -> Res<()> {
    for r in entries {
        let path = dir.join(RAW_DIR).join(&r.file);
        set.set(Resource {
            kind: (&r.kind).into(),
            name: (&r.name).into(),
            lang: r.language,
            codepage: r.codepage,
            data: fs::read(&path).map_err(at(&path))?,
        });
    }
    Ok(())
}

fn save_raw(
    dir: &Path,
    entries: &[RawResource],
    raw: &[Resource],
    old: &[RawResource],
    rep: &mut SaveReport,
) -> Res<()> {
    for (entry, r) in entries.iter().zip(raw) {
        let path = dir.join(RAW_DIR).join(&entry.file);
        let same = fs::read(&path).is_ok_and(|d| d == r.data);
        put(&path, &r.data, same, rep)?;
    }
    for r in old {
        if !entries.iter().any(|n| n.file == r.file) {
            remove_file(&dir.join(RAW_DIR).join(&r.file), rep)?;
        }
    }
    Ok(())
}

/// Files of one type by resource name (the upper-case file name).
fn list(dir: &Path, ext: &str) -> Res<BTreeMap<String, PathBuf>> {
    let mut out = BTreeMap::new();
    for e in fs::read_dir(dir).map_err(at(dir))? {
        let path = e.map_err(at(dir))?.path();
        let hidden = path
            .file_name()
            .is_some_and(|n| n.to_string_lossy().starts_with('.'));
        let matches = path
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case(ext));
        let (Some(stem), false, true) = (path.file_stem(), hidden, matches) else {
            continue;
        };
        let name = stem.to_string_lossy().to_uppercase();
        if !is_file_safe(&name) {
            return Err(at(&path)("the file name is not a valid resource name"));
        }
        if out.contains_key(&name) {
            return Err(at(&path)(
                "another file has the same name in different case",
            ));
        }
        out.insert(name, path);
    }
    Ok(out)
}

fn list_existing(dir: &Path, ext: &str) -> Res<BTreeMap<String, PathBuf>> {
    list_if(dir, ext, false)
}

/// Like [`list`], but a folder that does not exist is only an error if it is
/// `needed`.
fn list_if(dir: &Path, ext: &str, needed: bool) -> Res<BTreeMap<String, PathBuf>> {
    if needed || dir.is_dir() {
        list(dir, ext)
    } else {
        Ok(BTreeMap::new())
    }
}

fn path_for(on_disk: &BTreeMap<String, PathBuf>, dir: &Path, name: &str, ext: &str) -> PathBuf {
    on_disk
        .get(name)
        .cloned()
        .unwrap_or_else(|| dir.join(format!("{name}.{ext}")))
}

fn put(path: &Path, data: &[u8], unchanged: bool, rep: &mut SaveReport) -> Res<()> {
    if unchanged {
        rep.unchanged += 1;
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(at(dir))?;
    }
    fs::write(path, data).map_err(at(path))?;
    rep.written.push(path.to_path_buf());
    Ok(())
}

fn remove<'a>(
    names: impl Iterator<Item = &'a String>,
    on_disk: &BTreeMap<String, PathBuf>,
    rep: &mut SaveReport,
) -> Res<()> {
    for path in names.filter_map(|n| on_disk.get(n)) {
        remove_file(path, rep)?;
    }
    Ok(())
}

fn remove_file(path: &Path, rep: &mut SaveReport) -> Res<()> {
    if path.is_file() {
        fs::remove_file(path).map_err(at(path))?;
        rep.removed.push(path.to_path_buf());
    }
    Ok(())
}
