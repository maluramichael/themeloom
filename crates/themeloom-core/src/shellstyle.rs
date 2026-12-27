//! `shellstyle.dll`: the task pane at the left of XP's Explorer.
//!
//! A theme folder has one such file per color scheme, in
//! `Shell\<Scheme>\shellstyle.dll`:
//!
//! | Resource | Content |
//! |---|---|
//! | `UIFILE/1` | rules for the task pane, see [`crate::uifile`] |
//! | `UIFILE/2` | rules for the category view of the Control Panel |
//! | `BITMAP/10..26` | icons and watermarks of the sections and pages |
//! | `BITMAP/100..107` | arrows in the section headers |
//! | `BITMAP/110`, `112` | headers of the special and the normal sections |
//! | `STRING` | fonts, sizes, weights and a color as `0xBBGGRR` |
//! | `VERSION/1` | file version info |
//!
//! Everything else is carried through unchanged.

use std::collections::{BTreeMap, BTreeSet};

use themeloom_pe::{
    read_resources, rt, write_resource_dll, ResId, ResourceSet, WriteOptions, LANG_EN_US,
};

use crate::color::{dominant_hue, Adjust, Rgb};
use crate::dib::Dib;
use crate::msstyles::{read_strings, recolor_dib, write_string, StyleError};
use crate::uifile::UiFile;
use crate::version::{read_version, write_version, VersionError, VersionInfo};

/// Chroma from which a color of the Explorer bar is recolored. Lower than the
/// default of [`Adjust`], which spares the beige of dialogs: the bar has none,
/// but many pale tints that would stay blue next to the recolored ones.
const MIN_CHROMA: f32 = 0.02;

/// Name of the file on XP.
pub const FILE_NAME: &str = "shellstyle.dll";

fn uifile() -> ResId {
    ResId::name("UIFILE")
}

/// Summary of a recolor run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShellReport {
    pub bitmaps_changed: usize,
    pub ui_values_changed: usize,
    pub strings_changed: usize,
}

/// A loaded `shellstyle.dll`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShellStyle {
    pub resources: ResourceSet,
}

impl ShellStyle {
    pub fn from_bytes(data: &[u8]) -> Result<Self, StyleError> {
        let s = ShellStyle {
            resources: read_resources(data)?,
        };
        if s.uifile_ids().is_empty() {
            return Err(StyleError::Missing("UIFILE, not a shellstyle.dll".into()));
        }
        Ok(s)
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        write_resource_dll(&self.resources, &WriteOptions::default())
    }

    fn ids(&self, kind: &ResId) -> Vec<ResId> {
        let set = self.resources.sorted();
        let mut ids: Vec<ResId> = set
            .into_iter()
            .filter(|r| r.kind == *kind)
            .map(|r| r.name.clone())
            .collect();
        ids.dedup();
        ids
    }

    fn put(&mut self, kind: ResId, name: &ResId, data: Vec<u8>) {
        let lang = self
            .resources
            .get(&kind, name)
            .map_or(LANG_EN_US, |r| r.lang);
        self.resources.put(kind, name.clone(), lang, data);
    }

    pub fn uifile_ids(&self) -> Vec<ResId> {
        self.ids(&uifile())
    }

    pub fn uifile(&self, id: &ResId) -> Option<UiFile> {
        self.resources
            .get(&uifile(), id)
            .map(|r| UiFile::new(r.data.clone()))
    }

    pub fn set_uifile(&mut self, id: &ResId, file: &UiFile) {
        self.put(uifile(), id, file.as_bytes().to_vec());
    }

    pub fn bitmap_ids(&self) -> Vec<ResId> {
        self.ids(&ResId::Id(rt::BITMAP))
    }

    pub fn bitmap(&self, id: &ResId) -> Result<Dib, StyleError> {
        let r = self
            .resources
            .get(&ResId::Id(rt::BITMAP), id)
            .ok_or_else(|| StyleError::Missing(format!("bitmap {id}")))?;
        Dib::decode(&r.data).map_err(|e| StyleError::Dib(id.to_string(), e))
    }

    pub fn set_bitmap(&mut self, id: &ResId, dib: &Dib) {
        self.put(ResId::Id(rt::BITMAP), id, dib.encode());
    }

    pub fn strings(&self) -> BTreeMap<u32, String> {
        read_strings(&self.resources)
    }

    pub fn set_string(&mut self, id: u32, value: &str) {
        write_string(&mut self.resources, id, value);
    }

    pub fn version_info(&self) -> Option<Result<VersionInfo, VersionError>> {
        read_version(&self.resources)
    }

    pub fn set_version_info(&mut self, info: &VersionInfo) {
        write_version(&mut self.resources, info);
    }

    /// Copy whose VERSION strings name the theme it belongs to. `style` is the
    /// version info of the stamped visual style, see
    /// [`crate::version::stamped`].
    pub fn stamped(&self, style: &VersionInfo) -> ShellStyle {
        let mut info = match self.version_info() {
            Some(Ok(v)) => v,
            _ => VersionInfo::new([1, 0, 0, 0]),
        };
        let of_style = |key: &str| style.get(key).unwrap_or_default();
        let name = of_style("ProductName");
        info.set("CompanyName", of_style("CompanyName"));
        info.set("FileDescription", &format!("{name} Explorer Bar"));
        info.set("ProductName", name);
        info.set("InternalName", "shellstyle");
        info.set("OriginalFilename", FILE_NAME);
        info.set("LegalCopyright", of_style("LegalCopyright"));
        info.set("Comments", "Built with Themeloom");
        let mut out = self.clone();
        out.set_version_info(&info);
        out
    }

    /// Hue of the pane's chromatic colors.
    pub fn hue(&self) -> Option<f32> {
        let files = self.uifile_ids();
        let files = files.iter().filter_map(|id| self.uifile(id));
        dominant_hue(files.flat_map(|f| {
            f.colors()
                .into_iter()
                .filter(|c| c.is_visible())
                .map(|c| c.color)
        }))
    }

    /// Recolors bitmaps, `UIFILE` colors and color strings the way
    /// [`crate::VisualStyle::recolor_scheme`] does it for the style, only
    /// that pale tints change too. Key colors of transparent images stay.
    pub fn recolor(&mut self, adjust: &Adjust) -> ShellReport {
        let adjust = &Adjust {
            min_chroma: adjust.min_chroma.min(MIN_CHROMA),
            ..adjust.clone()
        };
        let mut rep = ShellReport::default();
        let mut keys = BTreeSet::from([Rgb::MAGENTA]);
        let files = self.uifile_ids();
        for f in files.iter().filter_map(|id| self.uifile(id)) {
            keys.extend(f.image_keys());
        }

        for id in &files {
            let Some(mut f) = self.uifile(id) else {
                continue;
            };
            let n = f.map_colors(|c| {
                (c.is_visible() && !keys.contains(&c.color)).then(|| adjust.apply(c.color))
            });
            if n > 0 {
                self.set_uifile(id, &f);
                rep.ui_values_changed += n;
            }
        }
        for id in self.bitmap_ids() {
            let Ok(mut dib) = self.bitmap(&id) else {
                continue;
            };
            if recolor_dib(&mut dib, adjust, &keys) {
                self.set_bitmap(&id, &dib);
                rep.bitmaps_changed += 1;
            }
        }
        for (id, text) in self.strings() {
            let Some(c) = parse_colorref(&text) else {
                continue;
            };
            let n = adjust.apply(c);
            if n != c {
                self.set_string(id, &format!("0x{:02X}{:02X}{:02X}", n.2, n.1, n.0));
                rep.strings_changed += 1;
            }
        }
        rep
    }
}

/// `0xBBGGRR`, the way C code writes a `COLORREF`. Luna's `0xFBF2EE` is the
/// `rgb(238,242,251)` of its `UIFILE`.
pub fn parse_colorref(text: &str) -> Option<Rgb> {
    let hex = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))?;
    let Rgb(b, g, r) = Rgb::parse_hex(hex).filter(|_| hex.len() == 6)?;
    Some(Rgb(r, g, b))
}

#[cfg(test)]
mod tests {
    use super::*;

    const UI: &str = "<style resid=taskpane>\r\nelement [id=atom(sectionlist)]\r\n{\r\n\
        background: gradient(argb(0,123,162,231), argb(0,99,117,214), 1);\r\n\
        bordercolor: rgb(255,0,255);\r\ncontent: rcbmp(110,6,#0054E3,0,0,1,0);\r\n}\r\n</style>\r\n";

    fn sample() -> ShellStyle {
        let mut head = Dib::new_rgba(2, 1);
        head.bpp = 24;
        head.set_pixel(0, 0, [0, 84, 227, 255]);
        head.set_pixel(1, 0, [41, 93, 206, 255]);
        let mut s = ShellStyle {
            resources: ResourceSet::new(),
        };
        s.set_uifile(&ResId::Id(1), &UiFile::new(UI));
        s.set_bitmap(&ResId::Id(110), &head);
        s.set_string(1, "Tahoma");
        s.set_string(100, "0xE35400");
        s.resources
            .put(rt::HTML, "A.CSS", 1033, b"rgb(0,84,227)".to_vec());
        s
    }

    #[test]
    fn write_and_load_keeps_everything() {
        let s = sample();
        let back = ShellStyle::from_bytes(&s.to_bytes()).unwrap();
        assert_eq!(back.resources.sorted(), s.resources.sorted());
        let none = write_resource_dll(&ResourceSet::new(), &WriteOptions::default());
        assert!(ShellStyle::from_bytes(&none).is_err());
    }

    #[test]
    fn recolor_reaches_text_bitmaps_and_the_color_string() {
        let mut s = sample();
        let rep = s.recolor(&Adjust::hue(60.0));
        assert_eq!(
            (
                rep.ui_values_changed,
                rep.bitmaps_changed,
                rep.strings_changed
            ),
            (2, 1, 1)
        );
        let head = s.bitmap(&ResId::Id(110)).unwrap();
        assert_eq!(head.pixel(0, 0), [0, 84, 227, 255], "key of the rcbmp");
        assert_ne!(head.pixel(1, 0), [41, 93, 206, 255]);
        let text = s.uifile(&ResId::Id(1)).unwrap();
        let text = String::from_utf8_lossy(text.as_bytes()).into_owned();
        assert!(text.contains("rgb(255,0,255)") && text.contains("#0054E3"));
        assert!(!text.contains("123,162,231"));
        let c = parse_colorref(&s.strings()[&100]).unwrap();
        assert_eq!(c, Adjust::hue(60.0).apply(Rgb(0, 84, 227)));
        assert_eq!(s.strings()[&1], "Tahoma");
        let html = s.resources.of_kind(&ResId::Id(rt::HTML)).next().unwrap();
        assert_eq!(html.data, b"rgb(0,84,227)");
    }

    #[test]
    fn color_strings() {
        assert_eq!(parse_colorref("0xFBF2EE"), Some(Rgb(238, 242, 251)));
        for t in [
            "700",
            "FBF2EE",
            "0x#BF2EE",
            "0xFBF2E",
            "0x00FBF2EE",
            "0xäöü",
        ] {
            assert_eq!(parse_colorref(t), None, "{t}");
        }
    }
}
