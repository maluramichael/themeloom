//! Windows XP visual style files (`.msstyles`).
//!
//! Layout of the resources written by Microsoft's `packthem` tool for XP:
//!
//! | Resource | Content |
//! |---|---|
//! | `TEXTFILE/THEMES_INI` | documentation, color schemes, sizes, substitutions |
//! | `TEXTFILE/<SIZE><COLOR>_INI` | class/part/state properties per color and size |
//! | `COLORNAMES/1` | color scheme ids, NUL separated UTF-16 |
//! | `SIZENAMES/1` | size ids |
//! | `FILERESNAMES/1` | names of the per-variant INI resources |
//! | `ORIGFILENAMES/1` | original INI file names |
//! | `COMBODATA/COMBO` | `[colors, sizes, file index per size and color]` |
//! | `MINDEPTH/1` | minimum color depth per variant |
//! | `PACKTHEM_VERSION/1` | `3` for XP |
//! | `BITMAP/<PATH>` | images, named after the `ImageFile` path |
//! | `STRING` | localized names (1000+ colors, 2000+ color tips, 3000+ sizes, 4000+ size tips, 5000+ documentation, 6000+ font overrides) |
//! | `VERSION/1` | file version info |

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use themeloom_pe::{
    read_image_info, read_resources, rt, write_resource_dll, ResId, ResourceSet, WriteOptions,
    LANG_EN_US,
};

use crate::color::{dominant_hue, Adjust, Rgb};
use crate::dib::{Dib, DibError};
use crate::ini::{image_resource_name, IniDoc};

#[derive(Debug)]
pub enum StyleError {
    Pe(themeloom_pe::PeError),
    Dib(String, DibError),
    Missing(String),
    Invalid(String),
}

impl fmt::Display for StyleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StyleError::Pe(e) => write!(f, "{e}"),
            StyleError::Dib(name, e) => write!(f, "bitmap {name}: {e}"),
            StyleError::Missing(what) => write!(f, "missing {what}"),
            StyleError::Invalid(why) => write!(f, "invalid visual style: {why}"),
        }
    }
}

impl std::error::Error for StyleError {}

impl From<themeloom_pe::PeError> for StyleError {
    fn from(e: themeloom_pe::PeError) -> Self {
        StyleError::Pe(e)
    }
}

/// One color/size combination with its INI resource.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Variant {
    pub color: String,
    pub size: String,
    /// Name of the `TEXTFILE` resource, e.g. `NORMALBLUE_INI`.
    pub resource: String,
}

/// Summary of a recolor run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RecolorReport {
    pub bitmaps_changed: usize,
    pub bitmaps_copied: usize,
    pub ini_values_changed: usize,
    pub source_hue: Option<f32>,
}

fn textfile() -> ResId {
    ResId::Name("TEXTFILE".into())
}

fn multi_sz(data: &[u8]) -> Vec<String> {
    let units: Vec<u16> = data
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    let mut out = Vec::new();
    let mut cur = Vec::new();
    for u in units {
        if u == 0 {
            if cur.is_empty() {
                break;
            }
            out.push(String::from_utf16_lossy(&cur));
            cur.clear();
        } else {
            cur.push(u);
        }
    }
    if !cur.is_empty() {
        out.push(String::from_utf16_lossy(&cur));
    }
    out
}

fn encode_multi_sz(items: &[String]) -> Vec<u8> {
    let mut out = Vec::new();
    for s in items {
        for u in s.encode_utf16() {
            out.extend_from_slice(&u.to_le_bytes());
        }
        out.extend_from_slice(&[0, 0]);
    }
    out.extend_from_slice(&[0, 0]);
    out
}

fn words(data: &[u8]) -> Vec<u16> {
    data.chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect()
}

/// All strings of the string tables in `set`, by id.
pub(crate) fn read_strings(set: &ResourceSet) -> BTreeMap<u32, String> {
    let mut out = BTreeMap::new();
    for r in set.of_kind(&ResId::Id(rt::STRING)) {
        let Some(block) = r.name.as_id().filter(|b| *b > 0) else {
            continue;
        };
        let mut off = 0usize;
        for i in 0..16u32 {
            let Some(len) = r
                .data
                .get(off..off + 2)
                .map(|b| u16::from_le_bytes([b[0], b[1]]) as usize)
            else {
                break;
            };
            off += 2;
            let Some(bytes) = r.data.get(off..off + 2 * len) else {
                break;
            };
            off += 2 * len;
            if len > 0 {
                out.insert(
                    (block as u32 - 1) * 16 + i,
                    String::from_utf16_lossy(&words(bytes)),
                );
            }
        }
    }
    out
}

/// Sets a string table entry in `set`, re-encoding its 16-string block.
pub(crate) fn write_string(set: &mut ResourceSet, id: u32, value: &str) {
    let block = (id / 16 + 1) as u16;
    let all = read_strings(set);
    let mut data = Vec::new();
    for i in 0..16u32 {
        let sid = (block as u32 - 1) * 16 + i;
        let s = if sid == id {
            Some(value.to_string())
        } else {
            all.get(&sid).cloned()
        };
        let units: Vec<u16> = s.map(|s| s.encode_utf16().collect()).unwrap_or_default();
        data.extend_from_slice(&(units.len() as u16).to_le_bytes());
        for u in units {
            data.extend_from_slice(&u.to_le_bytes());
        }
    }
    let lang = set
        .get(&ResId::Id(rt::STRING), &ResId::Id(block))
        .map_or(LANG_EN_US, |r| r.lang);
    set.put(rt::STRING, block, lang, data);
}

/// A visual style loaded from an `.msstyles` file.
#[derive(Clone, Debug)]
pub struct VisualStyle {
    /// Every resource of the file. Accessors below interpret parts of it;
    /// everything else is carried through unchanged.
    pub resources: ResourceSet,
    /// Whether the source file carried an appended signature.
    pub was_signed: bool,
}

impl VisualStyle {
    pub fn from_bytes(data: &[u8]) -> Result<Self, StyleError> {
        let info = read_image_info(data)?;
        let resources = read_resources(data)?;
        let style = VisualStyle {
            resources,
            was_signed: info.overlay_len > 0,
        };
        if style
            .resources
            .get(&textfile(), &ResId::Name("THEMES_INI".into()))
            .is_none()
        {
            return Err(StyleError::Missing("TEXTFILE/THEMES_INI".into()));
        }
        Ok(style)
    }

    /// Serializes to a new, unsigned `.msstyles` file.
    pub fn to_bytes(&self) -> Vec<u8> {
        write_resource_dll(&self.resources, &WriteOptions::default())
    }

    fn named(&self, kind: &str, name: impl Into<ResId>) -> Option<&[u8]> {
        self.resources
            .get(&ResId::Name(kind.into()), &name.into())
            .map(|r| r.data.as_slice())
    }

    fn lang_of(&self, kind: &ResId, name: &ResId) -> u16 {
        self.resources
            .get(kind, name)
            .map(|r| r.lang)
            .unwrap_or(LANG_EN_US)
    }

    pub fn color_names(&self) -> Vec<String> {
        self.named("COLORNAMES", 1u16)
            .map(multi_sz)
            .unwrap_or_default()
    }

    pub fn size_names(&self) -> Vec<String> {
        self.named("SIZENAMES", 1u16)
            .map(multi_sz)
            .unwrap_or_default()
    }

    pub fn file_res_names(&self) -> Vec<String> {
        self.named("FILERESNAMES", 1u16)
            .map(multi_sz)
            .unwrap_or_default()
    }

    /// Color/size combinations, resolved through `COMBODATA`.
    pub fn variants(&self) -> Result<Vec<Variant>, StyleError> {
        let colors = self.color_names();
        let sizes = self.size_names();
        let files = self.file_res_names();
        let combo = self
            .named("COMBODATA", "COMBO")
            .map(words)
            .ok_or_else(|| StyleError::Missing("COMBODATA".into()))?;
        if combo.len() < 2 {
            return Err(StyleError::Invalid("COMBODATA too short".into()));
        }
        let (nc, ns) = (combo[0] as usize, combo[1] as usize);
        if nc != colors.len() || ns != sizes.len() || combo.len() < 2 + nc * ns {
            return Err(StyleError::Invalid(format!(
                "COMBODATA says {nc} colors x {ns} sizes, names list {} x {}",
                colors.len(),
                sizes.len()
            )));
        }
        let mut out = Vec::new();
        for (ci, color) in colors.iter().enumerate() {
            for (si, size) in sizes.iter().enumerate() {
                let idx = combo[2 + si * nc + ci] as usize;
                let resource = files
                    .get(idx)
                    .ok_or_else(|| StyleError::Invalid(format!("file index {idx} out of range")))?
                    .clone();
                out.push(Variant {
                    color: color.clone(),
                    size: size.clone(),
                    resource,
                });
            }
        }
        Ok(out)
    }

    pub fn ini(&self, resource: &str) -> Option<IniDoc> {
        self.resources
            .get(&textfile(), &ResId::Name(resource.into()))
            .map(|r| IniDoc::from_utf16le(&r.data))
    }

    pub fn set_ini(&mut self, resource: &str, doc: &IniDoc) {
        let name = ResId::Name(resource.into());
        let lang = self.lang_of(&textfile(), &name);
        self.resources.put(textfile(), name, lang, doc.to_utf16le());
    }

    pub fn themes_ini(&self) -> IniDoc {
        self.ini("THEMES_INI").unwrap_or_else(|| IniDoc::parse(""))
    }

    pub fn bitmap_names(&self) -> Vec<String> {
        self.resources
            .of_kind(&ResId::Id(rt::BITMAP))
            .filter_map(|r| r.name.as_name().map(str::to_string))
            .collect()
    }

    pub fn bitmap(&self, name: &str) -> Result<Dib, StyleError> {
        let r = self
            .resources
            .get(&ResId::Id(rt::BITMAP), &ResId::Name(name.to_uppercase()))
            .ok_or_else(|| StyleError::Missing(format!("bitmap {name}")))?;
        Dib::decode(&r.data).map_err(|e| StyleError::Dib(name.into(), e))
    }

    pub fn set_bitmap(&mut self, name: &str, dib: &Dib) {
        let id = ResId::Name(name.to_uppercase());
        let lang = self.lang_of(&ResId::Id(rt::BITMAP), &id);
        self.resources.put(rt::BITMAP, id, lang, dib.encode());
    }

    /// All strings of the string tables, by id.
    pub fn strings(&self) -> BTreeMap<u32, String> {
        read_strings(&self.resources)
    }

    /// Sets a string table entry, re-encoding its 16-string block.
    pub fn set_string(&mut self, id: u32, value: &str) {
        write_string(&mut self.resources, id, value);
    }

    pub fn display_name(&self) -> Option<String> {
        self.themes_ini().get("documentation", "DisplayName")
    }

    /// Renames the style in `THEMES_INI` and the localized string table.
    pub fn set_display_name(&mut self, name: &str) {
        let mut t = self.themes_ini();
        t.set("documentation", "DisplayName", name);
        self.set_ini("THEMES_INI", &t);
        self.set_string(5000, name);
    }

    pub fn set_documentation(&mut self, key: &str, value: &str) {
        let mut t = self.themes_ini();
        t.set("documentation", key, value);
        self.set_ini("THEMES_INI", &t);
        let id = match key.to_ascii_lowercase().as_str() {
            "displayname" => Some(5000),
            "tooltip" => Some(5001),
            "company" => Some(5002),
            "author" => Some(5003),
            "copyright" => Some(5004),
            "url" => Some(5005),
            "version" => Some(5006),
            "description" => Some(5007),
            _ => None,
        };
        if let Some(id) = id {
            self.set_string(id, value);
        }
    }

    /// Display name of a color scheme as shown in the Display control panel.
    pub fn color_display_name(&self, color: &str) -> Option<String> {
        let idx = self
            .color_names()
            .iter()
            .position(|c| c.eq_ignore_ascii_case(color))?;
        self.strings()
            .get(&(1000 + idx as u32))
            .cloned()
            .or_else(|| {
                self.themes_ini()
                    .get(&format!("ColorScheme.{color}"), "DisplayName")
            })
    }

    pub fn set_color_display_name(&mut self, color: &str, name: &str) -> Result<(), StyleError> {
        let idx = self
            .color_names()
            .iter()
            .position(|c| c.eq_ignore_ascii_case(color))
            .ok_or_else(|| StyleError::Missing(format!("color scheme {color}")))?;
        let mut t = self.themes_ini();
        t.set(
            &format!("ColorScheme.{}", self.color_names()[idx]),
            "DisplayName",
            name,
        );
        self.set_ini("THEMES_INI", &t);
        self.set_string(1000 + idx as u32, name);
        Ok(())
    }

    /// Bitmap resource names referenced by the INIs of each color scheme.
    pub fn images_by_color(&self) -> Result<BTreeMap<String, BTreeSet<String>>, StyleError> {
        let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for v in self.variants()? {
            let doc = self
                .ini(&v.resource)
                .ok_or_else(|| StyleError::Missing(format!("TEXTFILE/{}", v.resource)))?;
            let set = out.entry(v.color.clone()).or_default();
            for e in doc.image_refs() {
                set.insert(image_resource_name(&e.value));
            }
        }
        Ok(out)
    }

    /// Image references that point at no bitmap resource.
    pub fn missing_images(&self) -> Result<Vec<String>, StyleError> {
        let have: BTreeSet<String> = self.bitmap_names().into_iter().collect();
        let mut out = BTreeSet::new();
        for set in self.images_by_color()?.values() {
            for n in set {
                if !have.contains(n) {
                    out.insert(n.clone());
                }
            }
        }
        Ok(out.into_iter().collect())
    }

    /// Transparent key colors declared in the INIs of a color scheme.
    fn transparent_keys(&self, color: &str) -> Result<BTreeSet<Rgb>, StyleError> {
        let mut keys = BTreeSet::new();
        keys.insert(Rgb::MAGENTA);
        for v in self
            .variants()?
            .iter()
            .filter(|v| v.color.eq_ignore_ascii_case(color))
        {
            if let Some(doc) = self.ini(&v.resource) {
                for (e, c) in doc.colors() {
                    if e.key.eq_ignore_ascii_case("TransparentColor") {
                        keys.insert(c);
                    }
                }
            }
        }
        Ok(keys)
    }

    /// Hue of the scheme's chromatic colors (from the INI values).
    pub fn scheme_hue(&self, color: &str) -> Result<Option<f32>, StyleError> {
        let mut colors = Vec::new();
        for v in self
            .variants()?
            .iter()
            .filter(|v| v.color.eq_ignore_ascii_case(color))
        {
            if let Some(doc) = self.ini(&v.resource) {
                colors.extend(
                    doc.colors()
                        .into_iter()
                        .filter(|(e, c)| {
                            !e.key.eq_ignore_ascii_case("TransparentColor") && *c != Rgb::MAGENTA
                        })
                        .map(|(_, c)| c),
                );
            }
        }
        Ok(dominant_hue(colors))
    }

    /// Recolors one color scheme: every bitmap it references and every RGB
    /// value in its INIs. Transparent key colors are left alone. Bitmaps that
    /// other schemes share are copied first so those schemes keep their look.
    pub fn recolor_scheme(
        &mut self,
        color: &str,
        adjust: &Adjust,
    ) -> Result<RecolorReport, StyleError> {
        let variants: Vec<Variant> = self
            .variants()?
            .into_iter()
            .filter(|v| v.color.eq_ignore_ascii_case(color))
            .collect();
        if variants.is_empty() {
            return Err(StyleError::Missing(format!("color scheme {color}")));
        }
        let mut report = RecolorReport {
            source_hue: self.scheme_hue(color)?,
            ..Default::default()
        };
        let keys = self.transparent_keys(color)?;
        let by_color = self.images_by_color()?;
        let mine = by_color
            .iter()
            .find(|(c, _)| c.eq_ignore_ascii_case(color))
            .map(|(_, s)| s.clone())
            .unwrap_or_default();
        let shared: BTreeSet<String> = by_color
            .iter()
            .filter(|(c, _)| !c.eq_ignore_ascii_case(color))
            .flat_map(|(_, s)| s.iter().cloned())
            .filter(|n| mine.contains(n))
            .collect();

        // INI values, plus redirecting shared image paths to private copies.
        let suffix = color.to_ascii_lowercase();
        let mut renames: BTreeMap<String, String> = BTreeMap::new();
        for v in &variants {
            let mut doc = self
                .ini(&v.resource)
                .ok_or_else(|| StyleError::Missing(format!("TEXTFILE/{}", v.resource)))?;
            report.ini_values_changed += doc.map_colors(|e, c| {
                if e.key.eq_ignore_ascii_case("TransparentColor") || keys.contains(&c) {
                    None
                } else {
                    Some(adjust.apply(c))
                }
            });
            for e in doc.image_refs() {
                let res = image_resource_name(&e.value);
                if shared.contains(&res) {
                    let new_path = match e.value.rfind('.') {
                        Some(dot) => format!("{}_{}{}", &e.value[..dot], suffix, &e.value[dot..]),
                        None => format!("{}_{}", e.value, suffix),
                    };
                    renames.insert(res.clone(), image_resource_name(&new_path));
                    doc.replace_value(e.line, &new_path);
                }
            }
            self.set_ini(&v.resource, &doc);
        }

        for name in &mine {
            let Ok(mut dib) = self.bitmap(name) else {
                continue;
            };
            if recolor_dib(&mut dib, adjust, &keys) {
                report.bitmaps_changed += 1;
            }
            let target = renames.get(name).cloned().unwrap_or_else(|| name.clone());
            if target != *name {
                report.bitmaps_copied += 1;
            }
            self.set_bitmap(&target, &dib);
        }
        Ok(report)
    }
}

/// Recolors a bitmap in place. Palettized images change their palette only,
/// so indices (and masks) stay exact. Returns whether anything changed.
pub fn recolor_dib(dib: &mut Dib, adjust: &Adjust, keys: &BTreeSet<Rgb>) -> bool {
    let mut changed = false;
    if dib.is_palettized() {
        if dib.bpp == 1 {
            return false;
        }
        for p in dib.palette.iter_mut() {
            let c = Rgb(p[0], p[1], p[2]);
            if keys.contains(&c) {
                continue;
            }
            let n = adjust.apply(c);
            if n != c {
                *p = [n.0, n.1, n.2, p[3]];
                changed = true;
            }
        }
        if changed {
            dib.refresh_from_palette();
        }
        return changed;
    }
    for px in dib.rgba.chunks_exact_mut(4) {
        if dib.bpp == 32 && px[3] == 0 {
            continue;
        }
        let c = Rgb(px[0], px[1], px[2]);
        if keys.contains(&c) {
            continue;
        }
        let n = adjust.apply(c);
        if n != c {
            px[0] = n.0;
            px[1] = n.1;
            px[2] = n.2;
            changed = true;
        }
    }
    changed
}

/// Writes a new `COLORNAMES`/`SIZENAMES`/`FILERESNAMES` style list.
pub fn encode_name_list(items: &[String]) -> Vec<u8> {
    encode_multi_sz(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multi_sz_roundtrip() {
        let items = vec!["NormalColor".to_string(), "Metallic".to_string()];
        assert_eq!(multi_sz(&encode_multi_sz(&items)), items);
    }

    #[test]
    fn recolor_palette_keeps_indices_and_magenta() {
        let mut d = Dib {
            width: 2,
            height: 1,
            bpp: 8,
            palette: vec![[0, 84, 227, 255], [255, 0, 255, 255]],
            indices: vec![0, 1],
            rgba: vec![0; 8],
        };
        d.refresh_from_palette();
        let keys: BTreeSet<Rgb> = [Rgb::MAGENTA].into_iter().collect();
        assert!(recolor_dib(&mut d, &Adjust::hue(55.0), &keys));
        assert_eq!(d.indices, vec![0, 1]);
        assert_eq!(d.pixel(1, 0), [255, 0, 255, 255]);
        assert_ne!(d.pixel(0, 0), [0, 84, 227, 255]);
    }

    #[test]
    fn recolor_skips_transparent_pixels() {
        let mut d = Dib::new_rgba(2, 1);
        d.set_pixel(0, 0, [0, 84, 227, 0]);
        d.set_pixel(1, 0, [0, 84, 227, 200]);
        recolor_dib(&mut d, &Adjust::hue(55.0), &BTreeSet::new());
        assert_eq!(d.pixel(0, 0), [0, 84, 227, 0]);
        assert_ne!(d.pixel(1, 0), [0, 84, 227, 200]);
        assert_eq!(d.pixel(1, 0)[3], 200);
    }
}
